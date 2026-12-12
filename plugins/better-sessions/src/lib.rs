//! Better Sessions: your signed-in devices with exact times, your own names
//! and a notice when a new one appears.
//!
//! Re-implemented from the behaviour of Vencord's and Equicord's
//! BetterSessions (GPL-3.0); the same list is read through `account.sessions`
//! and drawn on the plugin's own page and in a dialog (`/sessions`).

use std::collections::BTreeMap;

use kit::{Host, form, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

const SECTIONS: &[(&str, &[&str])] = &[
    ("New devices", &["check_on_start", "background_check", "check_interval", "notify_new", "how", "new_text", "tell_existing"]),
    ("Device list", &["show_new", "time_style", "clock", "show_location", "show_icons"]),
    ("Names", &["default_name", "named_mark", "forget_gone"]),
    ("Requests", &["min_gap"]),
];

/// Most notifications one look sends before they are one summary.
const MOST_SEPARATE: usize = 3;
/// Least seconds between two presses of Refresh.
const REFRESH_GAP: u64 = 10;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Session {
    pub id: String,
    pub last_used: Option<u64>,
    pub os: String,
    pub platform: String,
    pub location: String,
}

/// What is kept for a device: the name you gave it and whether it's unseen.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Saved {
    pub name: String,
    pub new: bool,
}

#[derive(Default)]
struct Sessions {
    host: Host,
    list: Vec<Session>,
    saved: BTreeMap<String, Saved>,
    loaded: bool,
    /// Whether a list was ever kept (the first look only learns the devices).
    known: bool,
    /// Devices drawn with NEW in the open list.
    fresh: Vec<String>,
    offset: i64,
    fetched_at: u64,
    waiting: bool,
    failed: Option<String>,
    renaming: Option<String>,
    draft: String,
    armed: Option<u64>,
    dialog_open: bool,
}

// ---- Time -------------------------------------------------------------

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// Discord's ISO 8601 time (`2026-11-20T10:00:00.123000+00:00`, `...Z`) as
/// Unix milliseconds.
pub fn parse_iso(text: &str) -> Option<u64> {
    let text = text.trim();
    let (date, rest) = text.split_once(['T', ' '])?;
    let mut d = date.split('-');
    let (y, m, day): (i64, i64, i64) = (d.next()?.parse().ok()?, d.next()?.parse().ok()?, d.next()?.parse().ok()?);
    let (clock, zone) = match rest.find(['Z', 'z', '+']).or_else(|| rest.rfind('-')) {
        Some(at) => (&rest[..at], &rest[at..]),
        None => (rest, "Z"),
    };
    let mut t = clock.split(':');
    let h: i64 = t.next()?.parse().ok()?;
    let min: i64 = t.next().unwrap_or("0").parse().ok()?;
    let sec_text = t.next().unwrap_or("0");
    let (whole, frac) = sec_text.split_once('.').unwrap_or((sec_text, ""));
    let sec: i64 = whole.parse().ok()?;
    let millis: i64 = format!("{frac:0<3}")[..3].parse().ok()?;
    let zone_minutes = match zone.as_bytes().first() {
        Some(b'+') | Some(b'-') => {
            let sign = if zone.starts_with('-') { -1 } else { 1 };
            let body = zone[1..].replace(':', "");
            if body.len() < 4 {
                return None;
            }
            let (zh, zm): (i64, i64) = (body[..2].parse().ok()?, body[2..4].parse().ok()?);
            sign * (zh * 60 + zm)
        }
        _ => 0,
    };
    let seconds = days_from_civil(y, m, day) * 86_400 + h * 3600 + (min - zone_minutes) * 60 + sec;
    u64::try_from(seconds * 1000 + millis).ok()
}

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// `at` as the local date and time: `Nov 20, 2026, 10:00:00` (24-hour) or
/// `Nov 20, 2026, 10:00:00 AM`.
pub fn exact(at: u64, offset_minutes: i64, twelve: bool) -> String {
    let seconds = (at / 1000) as i64 + offset_minutes * 60;
    let (y, m, d) = civil_from_days(seconds.div_euclid(86_400));
    let day = seconds.rem_euclid(86_400);
    let (h, min, s) = (day / 3600, day % 3600 / 60, day % 60);
    let date = format!("{} {d}, {y}", MONTHS[(m - 1) as usize]);
    if twelve {
        let (h12, ampm) = match h {
            0 => (12, "AM"),
            1..=11 => (h, "AM"),
            12 => (12, "PM"),
            _ => (h - 12, "PM"),
        };
        format!("{date}, {h12}:{min:02}:{s:02} {ampm}")
    } else {
        format!("{date}, {h:02}:{min:02}:{s:02}")
    }
}

/// How long before `now` `at` was, in words.
pub fn ago(at: u64, now: u64) -> String {
    let secs = now.saturating_sub(at) / 1000;
    let plural = |n: u64, unit: &str| if n == 1 { format!("1 {unit} ago") } else { format!("{n} {unit}s ago") };
    match secs {
        0..=119 => "Active recently".to_owned(),
        120..=3599 => plural(secs / 60, "minute"),
        3600..=86_399 => plural(secs / 3600, "hour"),
        86_400..=2_591_999 => plural(secs / 86_400, "day"),
        2_592_000..=31_535_999 => plural(secs / 2_592_000, "month"),
        _ => plural(secs / 31_536_000, "year"),
    }
}

// ---- Naming and looks --------------------------------------------------

/// `$os`, `$platform`, `$location` and `$name` replaced.
pub fn fill_words(template: &str, session: &Session, name: &str) -> String {
    template
        .replace("$os", &session.os)
        .replace("$platform", &session.platform)
        .replace("$location", &session.location)
        .replace("$name", name)
}

fn tidy(text: String) -> String {
    // A missing part leaves no dangling separator.
    let mut parts: Vec<&str> = text.split(" \u{b7} ").map(str::trim).filter(|part| !part.is_empty()).collect();
    parts.dedup();
    parts.join(" \u{b7} ")
}

/// The icon for the app or browser, one of Yapfast's.
pub fn platform_icon(platform: &str) -> &'static str {
    match platform {
        "Discord Android" | "Discord iOS" | "Discord Client" => "message",
        "Discord VR" => "headphones",
        "Android Chrome" | "Chrome iOS" | "Chrome" | "Edge" | "Firefox" | "Internet Explorer" | "Opera Mini" | "Opera"
        | "Mobile Safari" | "Safari" => "globe",
        "BlackBerry" | "Facebook Mobile" | "Android Mobile" => "inbox",
        _ => "id",
    }
}

/// The tone for the system, in place of the original's colours.
pub fn os_tone(os: &str) -> &'static str {
    match os {
        "Windows" | "Windows Mobile" => "accent",
        "Linux" => "warning",
        "Android" => "success",
        "Mac OS X" | "iOS" => "normal",
        "Horizon OS" => "link",
        _ => "muted",
    }
}

/// A short plain name for a session's id in a button's id (a widget id is at
/// most 64 plain characters; Discord's `id_hash` is a 44-character base64
/// string): the bytes in hex while short, else its 64-bit FNV-1a hash in hex.
fn hex(text: &str) -> String {
    if text.len() <= 24 {
        return text.bytes().map(|b| format!("{b:02x}")).collect();
    }
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

fn read_sessions(value: &Value) -> Vec<Session> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|row| {
            let text = |key: &str| row[key].as_str().unwrap_or_default().trim().to_owned();
            Some(Session {
                id: row["id_hash"].as_str()?.to_owned(),
                last_used: row["last_used"].as_str().and_then(parse_iso),
                os: text("os"),
                platform: text("platform"),
                location: text("location"),
            })
        })
        .collect()
}

impl Sessions {
    fn load(&mut self) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        if let Some(map) = self.host.get::<BTreeMap<String, Value>>("sessions") {
            self.known = true;
            self.saved = map
                .into_iter()
                .map(|(id, v)| (id, Saved { name: v["name"].as_str().unwrap_or_default().to_owned(), new: v["new"].as_bool().unwrap_or(false) }))
                .collect();
        }
    }

    fn save(&mut self) {
        let map: BTreeMap<&String, Value> = self.saved.iter().map(|(id, s)| (id, json!({ "name": s.name, "new": s.new }))).collect();
        self.host.put("sessions", &map);
        self.known = true;
    }

    fn name_of(&self, session: &Session) -> String {
        let own = self.saved.get(&session.id).map(|s| s.name.trim()).unwrap_or_default();
        if own.is_empty() {
            let name = tidy(fill_words(&self.host.string("default_name"), session, ""));
            if name.is_empty() { "Unknown device".to_owned() } else { name }
        } else {
            format!("{own}{}", self.host.string("named_mark"))
        }
    }

    // ---- Looking ---------------------------------------------------------

    /// Asks Discord for the list unless one was seen within the gap (`force`
    /// ignores the gap but not Refresh's own).
    fn look(&mut self, force: bool) {
        if self.waiting {
            return;
        }
        let now = kit::now_ms();
        let gap = if force { REFRESH_GAP } else { self.host.integer("min_gap").max(5) as u64 } * 1000;
        if self.fetched_at != 0 && now.saturating_sub(self.fetched_at) < gap {
            return;
        }
        self.waiting = true;
        if let Some(answer) = self.host.ask(method::ACCOUNT_SESSIONS, json!({}), "sessions") {
            self.reply("sessions", answer);
        }
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        match tag {
            "locale" => {
                if let HostReturn::Ok(value) = answer {
                    self.offset = value["utc_offset_minutes"].as_i64().unwrap_or(0);
                }
            }
            "sessions" => {
                self.waiting = false;
                match answer {
                    HostReturn::Ok(value) => {
                        self.failed = None;
                        self.fetched_at = kit::now_ms();
                        self.seen(read_sessions(&value));
                    }
                    HostReturn::Denied { .. } => self.failed = Some("Yapfast hasn't been allowed to read your devices.".into()),
                    _ => self.failed = Some("Discord didn't answer; try again in a moment.".into()),
                }
                self.draw();
            }
            _ => {}
        }
    }

    /// A new list: devices not seen before are saved as new and told about.
    fn seen(&mut self, list: Vec<Session>) {
        self.load();
        let first = !self.known;
        let mut fresh = Vec::new();
        for session in &list {
            if !self.saved.contains_key(&session.id) {
                self.saved.insert(session.id.clone(), Saved { name: String::new(), new: true });
                fresh.push(session.clone());
            }
        }
        if self.host.boolean("forget_gone") && !list.is_empty() {
            self.saved.retain(|id, _| list.iter().any(|s| &s.id == id));
        }
        self.list = list;
        self.save();
        if self.host.boolean("notify_new") && (!first || self.host.boolean("tell_existing")) {
            self.tell(&fresh);
        }
    }

    fn tell(&self, fresh: &[Session]) {
        if fresh.is_empty() {
            return;
        }
        let words: Vec<String> = if fresh.len() > MOST_SEPARATE {
            vec![format!("{} new sessions signed in to your account", fresh.len())]
        } else {
            let template = self.host.string("new_text");
            let template = if template.trim().is_empty() { "New session: $os \u{b7} $platform \u{b7} $location".to_owned() } else { template };
            fresh.iter().map(|s| tidy(fill_words(&template, s, &self.name_of(s)))).collect()
        };
        let how = self.host.string("how");
        for text in words {
            if how != "toast" {
                kit::post(method::NOTIFY_SEND, json!({ "text": text, "id": "new-session" }));
            }
            if how != "system" {
                ui::toast_full(&text, "shield", None, "new-session");
            }
        }
    }

    // ---- Drawing ---------------------------------------------------------

    fn device_rows(&self, rename: bool) -> Vec<Value> {
        let mut rows = Vec::new();
        if let Some(message) = &self.failed {
            rows.push(ui::row([ui::empty_state("shield", "Couldn't read your devices", message)]));
        } else if self.list.is_empty() {
            let (title, text) = if self.waiting || self.fetched_at == 0 {
                ("Looking at your devices", "This takes a moment.")
            } else {
                ("No devices", "Discord listed none.")
            };
            rows.push(ui::row([ui::empty_state("shield", title, text)]));
        }
        let now = kit::now_ms();
        let twelve = self.host.string("clock") == "12h";
        let style = self.host.string("time_style");
        let show_new = self.host.boolean("show_new");
        for session in &self.list {
            let saved = self.saved.get(&session.id);
            let is_new = show_new && (saved.is_some_and(|s| s.new) || self.fresh.contains(&session.id));
            let mut head = Vec::new();
            if self.host.boolean("show_icons") {
                head.push(ui::glyph(platform_icon(&session.platform), os_tone(&session.os)));
            }
            head.push(ui::heading(&self.name_of(session)));
            if is_new {
                head.push(ui::solid_badge("NEW", "danger"));
            }
            if rename {
                let mut button = ui::small(ui::secondary(&format!("rename.{}", hex(&session.id)), "Rename"));
                button["icon"] = json!("pencil");
                head.push(ui::at_end(button));
            }
            rows.push(ui::row(head));
            let mut line = Vec::new();
            // The title already says os and platform for an unnamed device, so the
            // line starts with the location; a custom name gets them added.
            let mut place = String::new();
            if self.host.boolean("show_location") && !session.location.is_empty() {
                place = session.location.clone();
            }
            if self.saved.get(&session.id).is_some_and(|saved| !saved.name.trim().is_empty()) {
                place = tidy(format!("{place} \u{b7} {} \u{b7} {}", session.os, session.platform));
            }
            if !place.is_empty() {
                line.push(ui::muted(&place));
            }
            if let Some(at) = session.last_used {
                let relative = ago(at, now);
                let full = exact(at, self.offset, twelve);
                let (shown, tip) = match style.as_str() {
                    "exact" => (full, None),
                    "relative" => (relative, None),
                    _ => (relative, Some(full)),
                };
                let cell = ui::muted(&format!("\u{b7} {shown}"));
                line.push(match tip {
                    Some(tip) => ui::tip(cell, &tip),
                    None => cell,
                });
            }
            let mut row = ui::row(line);
            row["indent"] = json!(1);
            rows.push(row);
        }
        rows
    }

    fn refresh_button() -> Value {
        let mut button = ui::small(ui::secondary("refresh", "Refresh"));
        button["icon"] = json!("refresh");
        button
    }

    fn page(&self) -> Value {
        let mut rows = vec![ui::row([ui::muted(
            "The devices signed in to your account, read from Discord. Names you give are kept here only, and nothing on this page can sign a device out.",
        )])];
        rows.push(ui::row([ui::caption(&format!("Devices \u{b7} {}", self.list.len())), ui::at_end(Self::refresh_button())]));
        rows.extend(self.device_rows(true));
        rows.extend(form::sections(SECTIONS));
        ui::tree(rows)
    }

    fn draw(&self) {
        ui::set_slot("settings.page", self.page());
        if self.dialog_open {
            self.list_dialog();
        }
    }

    fn list_dialog(&self) {
        let mut rows = vec![ui::row([ui::title("Devices")])];
        rows.push(ui::row([ui::caption(&format!("Devices \u{b7} {}", self.list.len())), ui::at_end(Self::refresh_button())]));
        rows.extend(self.device_rows(true));
        ui::dialog(ui::tree(rows));
    }

    fn rename_dialog(&self, session: &Session) {
        let default = tidy(fill_words(&self.host.string("default_name"), session, ""));
        let rows = vec![
            ui::row([ui::title("Rename")]),
            ui::row([ui::muted("New device name")]),
            ui::row([ui::input("name", &default, &self.draft)]),
            ui::row([ui::ghost("reset", "Reset name")]),
            ui::dialog_buttons(Some(("cancel", "Cancel")), ("save", "Save"), "primary"),
        ];
        ui::dialog(ui::tree(rows));
    }

    /// The list is on screen: what was unseen is shown with NEW once, and
    /// counts as seen from now on.
    fn viewed(&mut self) {
        self.load();
        self.fresh = self.saved.iter().filter(|(_, s)| s.new).map(|(id, _)| id.clone()).collect();
        let mut changed = false;
        for saved in self.saved.values_mut() {
            changed |= std::mem::take(&mut saved.new);
        }
        if changed {
            self.save();
        }
    }

    // ---- Timer -----------------------------------------------------------

    fn arm(&mut self) {
        let wanted = self.host.boolean("background_check").then(|| self.host.integer("check_interval").clamp(1, 1440) as u64 * 60_000);
        if wanted == self.armed {
            return;
        }
        if self.armed.is_some() {
            kit::post(method::TIMERS_CANCEL, json!({ "tag": "check" }));
        }
        if let Some(interval) = wanted {
            kit::post(method::TIMERS_EVERY, json!({ "interval_ms": interval, "tag": "check" }));
        }
        self.armed = wanted;
    }

    fn rename_from(&mut self, hexed: &str) {
        let Some(session) = self.list.iter().find(|s| hex(&s.id) == hexed).cloned() else { return };
        self.load();
        self.draft = self.saved.get(&session.id).map(|s| s.name.clone()).unwrap_or_default();
        self.renaming = Some(session.id.clone());
        self.rename_dialog(&session);
    }

    fn finish_rename(&mut self, save: bool, reset: bool) {
        if let Some(id) = self.renaming.take() {
            if save || reset {
                let name = if reset { String::new() } else { self.draft.trim().to_owned() };
                self.saved.entry(id).or_default().name = name;
                self.save();
            }
        }
        self.draft.clear();
        if self.dialog_open {
            self.list_dialog();
        } else {
            ui::clear_slot("dialog");
        }
        self.draw_page_only();
    }

    fn draw_page_only(&self) {
        ui::set_slot("settings.page", self.page());
    }
}

impl Plugin for Sessions {
    fn activate(&mut self, _ctx: &Context<'_>, activation: Activation) -> Result<()> {
        let _ = activation;
        self.host.load(MANIFEST);
        self.load();
        self.draw_page_only();
        if let Some(answer) = self.host.ask(method::APP_LOCALE, json!({}), "locale") {
            self.reply("locale", answer);
        }
        self.arm();
        if self.host.boolean("check_on_start") {
            self.look(true);
        }
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let touched = answers.touched();
        for (tag, answer) in answers.replies {
            self.reply(&tag, answer);
        }
        if touched {
            self.arm();
            self.draw();
        }
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag == "check" {
            self.look(false);
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Clicked { .. } => {
                self.dialog_open = true;
                self.viewed();
                self.look(false);
                self.list_dialog();
            }
            Input::Dismissed { slot } if slot == "dialog" => {
                if self.renaming.take().is_some() && self.dialog_open {
                    self.list_dialog();
                } else {
                    self.dialog_open = false;
                }
            }
            Input::Widget { slot, id, value, .. } if slot == "settings.page" && id == "#opened" => {
                let _ = value;
                self.viewed();
                self.look(false);
                self.draw_page_only();
            }
            Input::Widget { id, value, .. } => match id.as_str() {
                "refresh" => {
                    self.look(true);
                    self.draw();
                }
                "name" => self.draft = value,
                "save" => self.finish_rename(true, false),
                "reset" => self.finish_rename(false, true),
                "cancel" => self.finish_rename(false, false),
                other => {
                    if let Some(hexed) = other.strip_prefix("rename.") {
                        self.rename_from(hexed);
                    }
                }
            },
            _ => {}
        }
    }

    fn command(&mut self, _ctx: &Context<'_>, _command: Command) -> Result<Reply> {
        self.dialog_open = true;
        self.viewed();
        self.look(false);
        self.list_dialog();
        Ok(Reply::None)
    }
}

yapfast_plugin!(Sessions);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_is_on_the_page() {
        assert!(form::missing(MANIFEST, SECTIONS).is_empty(), "{:?}", form::missing(MANIFEST, SECTIONS));
    }

    #[test]
    fn iso_times_are_read() {
        assert_eq!(parse_iso("1970-01-01T00:00:01Z"), Some(1000));
        assert_eq!(parse_iso("2026-11-20T10:00:00.5+00:00"), Some(1_795_168_800_500));
        assert_eq!(parse_iso("2026-11-20T12:00:00+02:00"), parse_iso("2026-11-20T10:00:00Z"));
        assert_eq!(parse_iso("2026-11-20T10:00:00-05:30"), parse_iso("2026-11-20T15:30:00Z"));
        assert_eq!(parse_iso("nonsense"), None);
    }

    #[test]
    fn exact_times_are_local() {
        let at = parse_iso("2026-11-20T10:05:09Z").unwrap();
        assert_eq!(exact(at, 0, false), "Nov 20, 2026, 10:05:09");
        assert_eq!(exact(at, 0, true), "Nov 20, 2026, 10:05:09 AM");
        assert_eq!(exact(at, 120, true), "Nov 20, 2026, 12:05:09 PM");
        assert_eq!(exact(at, -600, false), "Nov 20, 2026, 00:05:09");
        assert_eq!(exact(at, -606, true), "Nov 19, 2026, 11:59:09 PM");
    }

    #[test]
    fn ago_words() {
        assert_eq!(ago(0, 60_000), "Active recently");
        assert_eq!(ago(0, 5 * 60_000), "5 minutes ago");
        assert_eq!(ago(0, 3_600_000), "1 hour ago");
        assert_eq!(ago(0, 3 * 86_400_000), "3 days ago");
        assert_eq!(ago(0, 90 * 86_400_000), "3 months ago");
    }

    #[test]
    fn names_fill_and_tidy() {
        let s = Session { id: "a".into(), last_used: None, os: "Linux".into(), platform: "Firefox".into(), location: String::new() };
        assert_eq!(tidy(fill_words("$os \u{b7} $platform \u{b7} $location", &s, "")), "Linux \u{b7} Firefox");
    }
}
