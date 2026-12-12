//! Friend Invites: your friend invite links, made, listed, copied and revoked.
//!
//! Follows Vencord's FriendInvites (GPL-3.0-or-later, afn and Dziurwa: the three slash commands) and Equicord's
//! FriendCodes (GPL-3.0-or-later, HypedDomi: the list on the Add Friend page with Copy, Create and Revoke all). Yapfast
//! draws the list inside the Add Friend page (`friends.add`); it is also the plugin's own settings page and a dialog the list command opens.
//! Calls: `friends.invites` (no click), `friends.invite_create` and `friends.invites_revoke` (a click: a typed command
//! or a button press is one), all `relationships.write`; `clipboard.write` for Copy.

use kit::{Host, form, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

const SECTIONS: &[(&str, &[&str])] = &[
    ("Links", &["copy_new", "link_form", "confirm_revoke"]),
    ("List", &["show_uses", "time_style", "clock"]),
];

/// Least seconds between two presses of Refresh.
const REFRESH_GAP: u64 = 10;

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


/// How long until `at`, in words.
pub fn until(at: u64, now: u64) -> String {
    if at <= now {
        return "Expired".to_owned();
    }
    let secs = (at - now) / 1000;
    let plural = |n: u64, unit: &str| if n == 1 { format!("Expires in 1 {unit}") } else { format!("Expires in {n} {unit}s") };
    match secs {
        0..=59 => "Expires in under a minute".to_owned(),
        60..=3599 => plural(secs / 60, "minute"),
        3600..=86_399 => plural(secs / 3600, "hour"),
        _ => plural(secs / 86_400, "day"),
    }
}

// ---- Invites ----------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Invite {
    pub code: String,
    /// Unix milliseconds; `None` for one that never expires.
    pub expires: Option<u64>,
    pub uses: u64,
    /// 0 is no limit.
    pub max_uses: u64,
}

/// A code Discord could have made: letters, digits, `-` and `_`.
fn clean_code(code: &str) -> bool {
    !code.is_empty() && code.len() <= 64 && code.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn read_invite(value: &Value) -> Option<Invite> {
    let code = value["code"].as_str().filter(|code| clean_code(code))?;
    Some(Invite {
        code: code.to_owned(),
        expires: value["expires_at"].as_str().and_then(parse_iso),
        uses: value["uses"].as_u64().unwrap_or(0),
        max_uses: value["max_uses"].as_u64().unwrap_or(0),
    })
}

fn read_invites(value: &Value) -> Vec<Invite> {
    value.as_array().map(|list| list.iter().filter_map(read_invite).collect()).unwrap_or_default()
}

/// The code as the setting writes it.
pub fn link(form: &str, code: &str) -> String {
    match form {
        "code" => code.to_owned(),
        "short" => format!("discord.gg/{code}"),
        _ => format!("https://discord.gg/{code}"),
    }
}

#[derive(Default)]
struct FriendInvites {
    host: Host,
    list: Vec<Invite>,
    /// The first answer of `friends.invites` came.
    loaded: bool,
    waiting: bool,
    failed: Option<String>,
    fetched_at: u64,
    /// Made in this session, marked NEW.
    fresh: Vec<String>,
    offset: i64,
    dialog_open: bool,
    confirming: bool,
}

impl FriendInvites {
    fn show(&self, invite: &Invite, now: u64) -> Vec<Value> {
        let form_of = self.host.string("link_form");
        let mut head = vec![ui::glyph("link", "accent"), ui::heading(&link(&form_of, &invite.code))];
        if self.fresh.contains(&invite.code) {
            head.push(ui::solid_badge("NEW", "success"));
        }
        let mut copy = ui::small(ui::secondary(&format!("copy.{}", invite.code), "Copy"));
        copy["icon"] = json!("copy");
        head.push(ui::at_end(copy));
        let mut rows = vec![ui::row(head)];
        let mut line = Vec::new();
        match invite.expires {
            Some(at) => {
                let relative = until(at, now);
                let full = exact(at, self.offset, self.host.string("clock") == "12h");
                let (shown, tip) = match self.host.string("time_style").as_str() {
                    "exact" => (if at <= now { format!("Expired {full}") } else { format!("Expires {full}") }, None),
                    "relative" => (relative, None),
                    _ => (relative, Some(full)),
                };
                let cell = ui::muted(&shown);
                line.push(match tip {
                    Some(tip) => ui::tip(cell, &tip),
                    None => cell,
                });
            }
            None => line.push(ui::muted("Never expires")),
        }
        if self.host.boolean("show_uses") {
            let used = if invite.max_uses == 0 { format!("Used {}", invite.uses) } else { format!("Used {}/{}", invite.uses, invite.max_uses) };
            line.push(ui::muted(&format!("\u{b7} {used}")));
        }
        let mut row = ui::row(line);
        row["indent"] = json!(1);
        rows.push(row);
        rows
    }

    fn toolbar(&self, lead: Option<Value>) -> Value {
        let mut refresh = ui::small(ui::secondary("refresh", "Refresh"));
        refresh["icon"] = json!("refresh");
        let mut create = ui::small(ui::primary("create", "Create"));
        create["icon"] = json!("plus");
        let mut revoke = ui::small(ui::danger("revoke", "Revoke all"));
        revoke["icon"] = json!("trash");
        let revoke = ui::enabled(revoke, !self.list.is_empty());
        let mut cells = Vec::new();
        cells.extend(lead);
        cells.extend([ui::at_end(refresh), ui::at_end(revoke), ui::at_end(create)]);
        ui::row(cells)
    }

    fn rows(&self, lead: Option<Value>) -> Vec<Value> {
        let mut rows = vec![self.toolbar(lead)];
        if let Some(why) = &self.failed {
            rows.push(ui::row([ui::muted(why)]));
        }
        if !self.loaded && self.failed.is_none() {
            rows.push(ui::row([ui::spinner("Loading your friend codes")]));
        } else if self.list.is_empty() && self.failed.is_none() {
            rows.push(ui::row([ui::muted("You don't have any friend codes yet.")]));
        }
        let now = kit::now_ms();
        for invite in &self.list {
            rows.extend(self.show(invite, now));
        }
        rows
    }

    /// The list for the Add Friend page's `friends.add` section. Nothing is asked of Discord when the page shows, so
    /// until the list was read it says to press Refresh.
    fn friends_add(&self) -> Value {
        let title = Some(ui::title("Friend Codes"));
        let mut rows = Vec::new();
        if self.loaded || self.failed.is_some() || self.waiting {
            rows.extend(self.rows(title));
        } else {
            rows.extend([self.toolbar(title), ui::row([ui::muted("Press Refresh to read your friend codes.")])]);
        }
        ui::tree(rows)
    }

    fn page(&self) -> Value {
        let mut rows = vec![ui::row([ui::muted(
            "Friend codes are links that let anyone who opens one send you a friend request. They expire, and Revoke all ends every one.",
        )])];
        rows.extend(self.rows(Some(ui::caption(&format!("Friend codes \u{b7} {}", self.list.len())))));
        rows.extend(form::sections(SECTIONS));
        ui::tree(rows)
    }

    fn list_dialog(&self) {
        let title = if self.loaded { format!("Friend codes \u{b7} {}", self.list.len()) } else { "Friend codes".to_owned() };
        let mut rows = vec![ui::row([ui::title(&title)])];
        rows.extend(self.rows(None));
        ui::dialog(ui::tree(rows));
    }

    fn confirm_dialog(&self) {
        ui::dialog(ui::tree([
            ui::row([ui::title("Revoke all friend codes?")]),
            ui::row([ui::muted(&format!("Every one of your {} friend codes stops working.", self.list.len()))]),
            ui::dialog_buttons(Some(("keep", "Cancel")), ("revoke_yes", "Revoke all"), "danger"),
        ]));
    }

    fn draw(&self) {
        ui::set_slot("settings.page", self.page());
        ui::set_slot("friends.add", self.friends_add());
        if self.confirming {
            self.confirm_dialog();
        } else if self.dialog_open {
            self.list_dialog();
        }
    }

    fn look(&mut self, force: bool) {
        if self.waiting {
            return;
        }
        let now = kit::now_ms();
        if force && self.fetched_at != 0 && now.saturating_sub(self.fetched_at) < REFRESH_GAP * 1000 {
            return;
        }
        self.waiting = true;
        if let Some(answer) = kit::friends::invites().ask(&mut self.host, "list") {
            self.reply("list", answer);
        }
    }

    fn create(&mut self) {
        if let Some(answer) = kit::friends::create_invite().ask(&mut self.host, "create") {
            self.reply("create", answer);
        }
    }

    fn revoke(&mut self) {
        if let Some(answer) = kit::friends::revoke_invites().ask(&mut self.host, "revoke") {
            self.reply("revoke", answer);
        }
    }

    fn copy(&mut self, code: &str, tag: &str) {
        let text = link(&self.host.string("link_form"), code);
        if let Some(answer) = self.host.ask(method::CLIPBOARD_WRITE, json!({ "text": text }), tag) {
            self.reply(tag, answer);
        }
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        match tag {
            "locale" => {
                if let HostReturn::Ok(value) = answer {
                    self.offset = value["utc_offset_minutes"].as_i64().unwrap_or(0);
                }
            }
            "list" => {
                self.waiting = false;
                match answer {
                    HostReturn::Ok(value) => {
                        self.failed = None;
                        self.loaded = true;
                        self.fetched_at = kit::now_ms();
                        self.list = read_invites(&value);
                        self.fresh.retain(|code| self.list.iter().any(|invite| &invite.code == code));
                    }
                    other => {
                        self.failed = Some(match other {
                            HostReturn::Denied { .. } => "Yapfast hasn't been allowed to read your friend codes.".to_owned(),
                            _ => "Couldn't read your friend codes; try Refresh in a moment.".to_owned(),
                        });
                    }
                }
                self.draw();
            }
            "create" => match answer {
                HostReturn::Ok(value) => {
                    let Some(invite) = read_invite(&value) else {
                        ui::toast_icon("Discord made no friend code.", "close");
                        return;
                    };
                    let words = link(&self.host.string("link_form"), &invite.code);
                    self.list.retain(|have| have.code != invite.code);
                    self.fresh.push(invite.code.clone());
                    self.list.push(invite.clone());
                    self.failed = None;
                    self.loaded = true;
                    ui::toast_full(&format!("Friend code made: {words}"), "link", None, "");
                    if self.host.boolean("copy_new") {
                        self.copy(&invite.code, "copied_new");
                    }
                    self.draw();
                }
                other => ui::toast_icon(&format!("Couldn't make a friend code: {}", kit::request::refusal(&other).unwrap_or_default()), "close"),
            },
            "revoke" => match answer {
                HostReturn::Ok(_) => {
                    self.list.clear();
                    self.fresh.clear();
                    self.failed = None;
                    self.loaded = true;
                    ui::toast_icon("All friend invites have been revoked.", "check");
                    self.draw();
                }
                other => ui::toast_icon(&format!("Couldn't revoke the friend codes: {}", kit::request::refusal(&other).unwrap_or_default()), "close"),
            },
            "copy" => {
                if matches!(answer, HostReturn::Ok(_)) {
                    ui::toast_icon("Friend code copied", "copy");
                } else {
                    ui::toast_icon("Couldn't copy: press Copy again.", "close");
                }
            }
            // A new code's copy comes a moment after the click and can be late: the code stays in the list to copy.
            _ => {}
        }
    }

    fn close_confirm(&mut self) {
        self.confirming = false;
        if self.dialog_open {
            self.list_dialog();
        } else {
            ui::clear_slot("dialog");
        }
    }
}

impl Plugin for FriendInvites {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        if let Some(answer) = self.host.ask(method::APP_LOCALE, json!({}), "locale") {
            self.reply("locale", answer);
        }
        // Nothing is asked of Discord until the page or the list is opened.
        ui::set_slot("settings.page", self.page());
        ui::set_slot("friends.add", self.friends_add());
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let touched = answers.touched();
        for (tag, answer) in answers.replies {
            self.reply(&tag, answer);
        }
        if touched {
            self.draw();
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Dismissed { slot } if slot == "dialog" => {
                if self.confirming {
                    self.confirming = false;
                    if self.dialog_open {
                        self.list_dialog();
                    }
                } else {
                    self.dialog_open = false;
                }
            }
            Input::Widget { slot, id, .. } if (slot == "settings.page" || slot == "friends.add") && id == "#opened" => {
                self.look(false);
                self.draw();
            }
            Input::Widget { id, .. } => match id.as_str() {
                "refresh" => {
                    self.look(true);
                    self.draw();
                }
                "create" => self.create(),
                "revoke" => {
                    if self.list.is_empty() {
                        return;
                    }
                    if self.host.boolean("confirm_revoke") {
                        self.confirming = true;
                        self.confirm_dialog();
                    } else {
                        self.revoke();
                    }
                }
                "revoke_yes" => {
                    self.revoke();
                    self.close_confirm();
                }
                "keep" => self.close_confirm(),
                other => {
                    if let Some(code) = other.strip_prefix("copy.").filter(|code| clean_code(code)) {
                        let code = code.to_owned();
                        self.copy(&code, "copy");
                    }
                }
            },
            _ => {}
        }
    }

    fn command(&mut self, _ctx: &Context<'_>, command: Command) -> Result<Reply> {
        match command.name.as_str() {
            "create-friend-invite" => self.create(),
            "view-friend-invites" => {
                self.dialog_open = true;
                self.list_dialog();
                self.look(false);
            }
            "revoke-friend-invites" => {
                if self.host.boolean("confirm_revoke") && !(self.loaded && self.list.is_empty()) {
                    self.confirming = true;
                    self.confirm_dialog();
                } else {
                    self.revoke();
                }
            }
            _ => {}
        }
        Ok(Reply::None)
    }
}

yapfast_plugin!(FriendInvites);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_parses() {
        let manifest: yapfast_pdk::json::Value = yapfast_pdk::json::from_str(MANIFEST).expect("the manifest is JSON");
        assert!(manifest["settings"].is_array());
    }

    #[test]
    fn invites_are_read() {
        let list = read_invites(&json!([
            { "code": "abc", "expires_at": "2026-11-20T10:05:09Z", "uses": 1, "max_uses": 5 },
            { "code": "has space" },
            { "code": "x-y_z", "expires_at": null }
        ]));
        assert_eq!(list.len(), 2);
        assert_eq!(list[0], Invite { code: "abc".into(), expires: parse_iso("2026-11-20T10:05:09Z"), uses: 1, max_uses: 5 });
        assert_eq!(list[1].expires, None);
        assert!(read_invites(&json!({})).is_empty());
    }

    #[test]
    fn links() {
        assert_eq!(link("https", "a"), "https://discord.gg/a");
        assert_eq!(link("short", "a"), "discord.gg/a");
        assert_eq!(link("code", "a"), "a");
    }

    #[test]
    fn expiry_words() {
        assert_eq!(until(10, 20), "Expired");
        assert_eq!(until(60_000 + 1, 0), "Expires in 1 minute");
        assert_eq!(until(3 * 86_400_000, 0), "Expires in 3 days");
        assert_eq!(until(30_000, 0), "Expires in under a minute");
    }

    #[test]
    fn exact_times_are_local() {
        let at = parse_iso("2026-11-20T10:05:09Z").unwrap();
        assert_eq!(exact(at, 120, true), "Nov 20, 2026, 12:05:09 PM");
    }
}
