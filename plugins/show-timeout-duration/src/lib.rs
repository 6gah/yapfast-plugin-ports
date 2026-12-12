//! Show Timeout Duration: how long someone's timeout has left.
//!
//! Re-implemented from the behaviour of Vencord's ShowTimeoutDuration
//! (GPL-3.0); no code of it is used. The original shows a timed-out member's
//! remaining time beside the timeout icon on their messages, or in its
//! tooltip. Here the open conversation's member list (`people.members`, which
//! carries each member's `timed_out_until`) is read when the conversation
//! opens, when people come and go, and on a timer; a message's author line gets
//! a badge with the time left, the member list a badge with when it ends, and
//! the rows on screen are asked again each time the timer runs while anyone is
//! timed out, so the time keeps counting down. The member list's badges are
//! asked again (`ui.redecorate_members`) when who is timed out changes, and a
//! profile that opens (`profile_open`) gets a line of its own when its person
//! is timed out.

use std::collections::HashMap;

use kit::ui::hex_colour;
use kit::{AuthorBadge, Badge, Decorate, DecorateRequest, Decoration, Host, MemberRequest, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const MINUTE: u64 = 60_000;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;

/// The time left, `short` as `2h 13m` or `long` as `2 hours 13 minutes`.
pub fn left(ms: u64, long: bool) -> String {
    if ms < MINUTE {
        return if long { "less than a minute".to_owned() } else { "<1m".to_owned() };
    }
    // Rounded up, so a timeout never reads as over while it still runs.
    let minutes = ms.div_ceil(MINUTE);
    let (days, hours, minutes) = (minutes / (24 * 60), minutes / 60 % 24, minutes % 60);
    let unit = |n: u64, one: &str, short: &str| {
        if long { format!("{n} {one}{}", if n == 1 { "" } else { "s" }) } else { format!("{n}{short}") }
    };
    let parts: Vec<String> = if days > 0 {
        [(days, "day", "d"), (hours, "hour", "h")].iter().filter(|(n, ..)| *n > 0).map(|(n, one, short)| unit(*n, one, short)).collect()
    } else if hours > 0 {
        [(hours, "hour", "h"), (minutes, "minute", "m")].iter().filter(|(n, ..)| *n > 0).map(|(n, one, short)| unit(*n, one, short)).collect()
    } else {
        vec![unit(minutes, "minute", "m")]
    };
    parts.join(" ")
}

/// The day of a count of days since 1970-01-01: (year, month, day).
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// When it ends in this computer's time: `14:05` today, `3 Dec 14:05` on
/// another day.
pub fn ends(until: u64, now: u64, offset_minutes: i64) -> String {
    let local = |ms: u64| ms as i64 + offset_minutes * 60_000;
    let (end, today) = (local(until), local(now));
    let minutes = end.div_euclid(60_000);
    let clock = format!("{:02}:{:02}", minutes.div_euclid(60).rem_euclid(24), minutes.rem_euclid(60));
    let day = end.div_euclid(DAY as i64);
    if day == today.div_euclid(DAY as i64) {
        return clock;
    }
    let (_, month, date) = civil(day);
    format!("{date} {} {clock}", MONTHS[(month - 1) as usize])
}

/// The tone a badge takes for the setting: "red" is the danger tone, a solid red chip with
/// white words (not the warning ground with red words, which reads badly). An author badge may
/// not take the `danger` tone (Yapfast keeps it for itself), so on the author line "red" is the
/// colour settings' chip: the original's red to start with, the words white.
fn tone_of(tone: &str) -> &str {
    if tone == "red" { "danger" } else { kit::tone_or(tone, "warning") }
}

/// How the time shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    /// `inline` puts the time on the badge; `tooltip` keeps it in the tooltip.
    pub style: String,
    /// `short`, `long` or `clock`.
    pub format: String,
    pub tone: String,
    /// The chip's ground and words for "red", `#rrggbb`; empty takes the theme's accent.
    pub red: String,
    pub red_text: String,
    pub offset_minutes: i64,
}

/// The author line's badge for a timeout that ends at `until`, or nothing
/// once it has ended.
pub fn author_badge(until: u64, now: u64, shown: &Shown) -> Option<Value> {
    if until <= now {
        return None;
    }
    let rest = until - now;
    let end = ends(until, now, shown.offset_minutes);
    let words = match shown.format.as_str() {
        "clock" => format!("until {end}"),
        "long" => format!("{} left", left(rest, true)),
        _ => {
            // The original's words when they fit an author badge's 24.
            let full = format!("{} timeout remaining", left(rest, false));
            if full.chars().count() <= 24 { full } else { format!("{} left", left(rest, false)) }
        }
    };
    let tooltip = format!("Timed out for {} more, until {end}", left(rest, true));
    let text = if shown.style == "tooltip" { "Timed out".to_owned() } else { words };
    // Red is a solid red chip with white words, as the member list's: never red words on amber.
    let badge = AuthorBadge::new(&text, if shown.tone == "red" { "accent" } else { kit::tone_or(&shown.tone, "warning") }).tip(&tooltip);
    let badge = match (shown.tone == "red", hex_colour(&shown.red)) {
        (true, Some(red)) => match hex_colour(&shown.red_text) {
            Some(words) => badge.colour(&red).text_colour(&words),
            None => badge.colour(&red),
        },
        _ => badge,
    };
    Decoration::author([badge]).into_answer()
}

/// The member list's badge: when it ends, which stays true however long the
/// list keeps it (the list doesn't ask again while it stays the same).
pub fn member_badge(until: u64, now: u64, shown: &Shown) -> Option<Value> {
    if until <= now {
        return None;
    }
    let tone = match shown.tone.as_str() {
        "warning" | "muted" | "accent" => shown.tone.as_str(),
        "red" => "danger",
        _ => "warning",
    };
    Some(json!({ "text": ui::clip(&format!("until {}", ends(until, now, shown.offset_minutes)), 16), "tone": tone }))
}

/// The bare Discord id in a Yapfast id such as `discord:123`: its last run of
/// digits, or the id as it is.
pub fn bare(id: &str) -> &str {
    id.rsplit(|c: char| !c.is_ascii_digit()).find(|part| !part.is_empty()).unwrap_or(id)
}

/// The timeouts in a `people.members` answer, by Discord id.
pub fn timeouts(members: &Value) -> HashMap<String, u64> {
    let mut out = HashMap::new();
    for member in members.as_array().into_iter().flatten() {
        let (Some(id), Some(until)) = (member["id"].as_str().or(member["person"].as_str()), member["timed_out_until"].as_u64()) else { continue };
        out.insert(bare(id).to_owned(), until);
    }
    out
}

#[derive(Default)]
struct Timeouts {
    host: Host,
    /// The open conversation's timed-out members, by Discord id.
    until: HashMap<String, u64>,
    /// The server those members are of.
    server: String,
    /// The time when they were last read, which decorations count from.
    now: u64,
    offset_minutes: i64,
    shown: Option<Shown>,
}

impl Timeouts {
    fn shown(&mut self) -> Shown {
        if let Some(shown) = &self.shown {
            return shown.clone();
        }
        let shown = Shown {
            style: self.host.string("style"),
            format: self.host.string("format"),
            tone: self.host.string("tone"),
            red: self.host.string("red_colour"),
            red_text: self.host.string("red_text_colour"),
            offset_minutes: self.offset_minutes,
        };
        self.shown = Some(shown.clone());
        shown
    }

    /// Reads the open member list again; whether anything changed that the
    /// rows on screen show.
    fn read(&mut self) -> bool {
        self.now = kit::now_ms();
        let found = match self.host.ask(method::PEOPLE_MEMBERS, json!({}), "members") {
            Some(HostReturn::Ok(members)) => timeouts(&members),
            // No member list is open, or this Yapfast has no such read.
            _ => HashMap::new(),
        };
        let now = self.now;
        let found: HashMap<String, u64> = found.into_iter().filter(|(_, until)| *until > now).collect();
        let changed = found != self.until;
        self.until = found;
        changed
    }

    fn locale(&mut self) {
        if let Some(HostReturn::Ok(locale)) = self.host.ask(method::APP_LOCALE, json!({}), "locale")
            && let Some(offset) = locale["utc_offset_minutes"].as_i64()
        {
            self.offset_minutes = offset;
            self.shown = None;
        }
    }

    /// The timer's run: what is shown counts down, and a timeout that began
    /// or ended shows.
    fn tick(&mut self) {
        let had = !self.until.is_empty();
        let changed = self.read();
        if (changed || had || !self.until.is_empty()) && self.host.boolean("chat") {
            kit::redecorate();
        }
        // The member list keeps a badge until it is asked again: who is timed
        // out (or until when) changed.
        if changed && self.host.boolean("members") {
            kit::redecorate_members();
        }
    }

    fn arm(&self) {
        let seconds = self.host.integer("every").clamp(5, 600) as u64;
        kit::post(method::TIMERS_EVERY, json!({ "interval_ms": seconds * 1000, "tag": "tick" }));
    }

    /// A profile opened: a line on it when that person is timed out, none
    /// (and the last one taken away) when not.
    fn profile(&mut self, person: &str) {
        let id = bare(person).to_owned();
        if !self.host.boolean("profile") {
            ui::clear_slot_for("profile.section", person);
            return;
        }
        // The list may have changed since the timer last read it.
        self.read();
        let now = self.now;
        match self.until.get(&id) {
            Some(&until) if until > now => {
                let offset = self.shown().offset_minutes;
                ui::set_slot_for(
                    "profile.section",
                    person,
                    ui::tree([ui::row([
                        {
                            let tone = self.host.string("tone");
                            ui::badge("Timed out", tone_of(&tone))
                        },
                        ui::muted(&format!("{} more, until {}", left(until - now, true), ends(until, now, offset))),
                    ])]),
                );
            }
            _ => ui::clear_slot_for("profile.section", person),
        }
    }

    fn same_server(&self, room: &str) -> bool {
        let server = kit::text::room_parts(room).map(|(server, _)| server).unwrap_or_default();
        self.server.is_empty() || server == self.server
    }
}

impl Decorate for Timeouts {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        if self.until.is_empty() || !self.host.boolean("chat") || !self.same_server(&request.room) {
            return None;
        }
        let until = *self.until.get(bare(&request.author))?;
        let shown = self.shown();
        author_badge(until, self.now, &shown)
    }
}

impl Badge for Timeouts {
    fn member(&mut self, request: MemberRequest) -> Option<Value> {
        if self.until.is_empty() || !self.host.boolean("members") {
            return None;
        }
        let member = bare(&request.member).to_owned();
        let until = *self.until.get(&member)?;
        let shown = self.shown();
        member_badge(until, self.now, &shown)
    }
}

/// The plugin's page: its settings in sections, the original's Display
/// Style with the messages it is about.
pub const SECTIONS: &[(&str, &[&str])] = &[
    ("On messages", &["chat", "style", "format"]),
    ("Member list and profiles", &["members", "profile"]),
    ("Badge and countdown", &["tone", "red_colour", "red_text_colour", "every"]),
];

fn draw_page() {
    kit::form::show(None, SECTIONS);
}

impl Plugin for Timeouts {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // Read now, in activate's 2 s, not inside a 16 ms decoration.
        self.host.read_all();
        self.locale();
        self.read();
        self.arm();
        // Everyone's section: none (a person's own line is drawn as it opens).
        ui::clear_slot("profile.section");
        draw_page();
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        if let Input::Widget { slot, id, .. } = input
            && slot == "settings.page"
            && id == "#opened"
        {
            draw_page();
        }
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            self.shown = None;
            if answers.settings.iter().any(|key| key == "every") {
                self.arm();
            }
            kit::redecorate();
            if self.host.boolean("members") {
                kit::redecorate_members();
            }
        }
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag == "tick" {
            self.locale();
            self.tick();
        }
        Ok(())
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        match event.kind().to_string().as_str() {
            "room_selected" => {
                self.server = event.payload()["server"].as_str().unwrap_or_default().to_owned();
                self.until.clear();
                self.tick();
            }
            "member_join" | "member_leave" => self.tick(),
            _ => {
                if let Some(opened) = kit::ProfileOpen::of(&event) {
                    self.profile(&opened.person);
                }
            }
        }
        Ok(())
    }
}

yapfast_plugin!(Timeouts);
kit::export!(decorate: Timeouts);
kit::export!(member_decorate: Timeouts);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_is_in_a_section() {
        assert!(kit::form::missing(MANIFEST, SECTIONS).is_empty());
    }

    const NOW: u64 = 1_767_225_600_000; // 2026-01-01 00:00 UTC

    fn shown(style: &str, format: &str) -> Shown {
        Shown { style: style.into(), format: format.into(), tone: "warning".into(), red: "#ed4245".into(), red_text: "#ffffff".into(), offset_minutes: 0 }
    }

    #[test]
    fn time_left() {
        assert_eq!(left(30_000, false), "<1m");
        assert_eq!(left(30_000, true), "less than a minute");
        assert_eq!(left(5 * MINUTE, false), "5m");
        assert_eq!(left(5 * MINUTE - 1, false), "5m", "rounded up");
        assert_eq!(left(2 * HOUR + 13 * MINUTE, false), "2h 13m");
        assert_eq!(left(2 * HOUR + 13 * MINUTE, true), "2 hours 13 minutes");
        assert_eq!(left(HOUR, true), "1 hour");
        assert_eq!(left(3 * DAY + 4 * HOUR, false), "3d 4h");
        assert_eq!(left(27 * DAY + 23 * HOUR + 59 * MINUTE, true), "27 days 23 hours");
    }

    #[test]
    fn when_it_ends() {
        assert_eq!(ends(NOW + 14 * HOUR + 5 * MINUTE, NOW, 0), "14:05");
        assert_eq!(ends(NOW + 14 * HOUR, NOW, 60), "15:00");
        assert_eq!(ends(NOW + 2 * DAY + HOUR, NOW, 0), "3 Jan 01:00");
        assert_eq!(ends(NOW + HOUR, NOW, -120), "23:00", "west of UTC, still that evening");
        assert_eq!(ends(NOW + 3 * HOUR, NOW, -120), "1 Jan 01:00", "past local midnight");
        assert_eq!(civil(0), (1970, 1, 1));
    }

    #[test]
    fn badges() {
        let until = NOW + 2 * HOUR + 13 * MINUTE;
        assert_eq!(
            author_badge(until, NOW, &shown("inline", "short")).unwrap(),
            json!({ "author": [{ "text": "2h 13m timeout remaining", "tone": "warning", "tooltip": "Timed out for 2 hours 13 minutes more, until 02:13" }] })
        );
        assert_eq!(author_badge(until, NOW, &shown("tooltip", "short")).unwrap()["author"][0]["text"], "Timed out");
        assert_eq!(author_badge(until, NOW, &shown("inline", "clock")).unwrap()["author"][0]["text"], "until 02:13");
        assert!(author_badge(NOW, NOW, &shown("inline", "short")).is_none(), "an ended timeout shows nothing");
        let long = author_badge(NOW + 27 * DAY + 23 * HOUR, NOW, &shown("inline", "long")).unwrap();
        assert!(long["author"][0]["text"].as_str().unwrap().chars().count() <= 24);
        let red = Shown { tone: "red".into(), ..shown("inline", "short") };
        let made = author_badge(until, NOW, &red).unwrap();
        assert_eq!((made["author"][0]["colour"].as_str(), made["author"][0]["text_colour"].as_str()), (Some("#ed4245"), Some("#ffffff")));
        assert_eq!(author_badge(NOW + 27 * DAY + 23 * HOUR, NOW, &red).unwrap()["author"][0]["text"], "27d 23h left");
        assert_eq!(member_badge(until, NOW, &red).unwrap()["tone"], "danger");
        assert_eq!(member_badge(until, NOW, &shown("inline", "short")).unwrap(), json!({ "text": "until 02:13", "tone": "warning" }));
        assert!(member_badge(NOW + 3 * DAY, NOW, &shown("inline", "short")).unwrap()["text"].as_str().unwrap().chars().count() <= 16);
    }

    #[test]
    fn the_member_list_answer() {
        let members = json!([
            { "id": "discord:500", "name": "ada", "roles": [], "timed_out_until": NOW + HOUR },
            { "id": "600", "name": "bob", "roles": [] },
            "odd"
        ]);
        assert_eq!(timeouts(&members), HashMap::from([("500".to_owned(), NOW + HOUR)]));
        assert!(timeouts(&json!(true)).is_empty());
    }
}
