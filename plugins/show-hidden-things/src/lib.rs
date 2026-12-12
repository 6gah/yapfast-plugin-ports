//! Show Hidden Things: what Discord shows only to moderators, shown to you.
//!
//! Re-implemented from the behaviour of Vencord's and Equicord's
//! ShowHiddenThings (GPL-3.0); no code of either is used. The original lifts
//! the permission test from three Discord screens: the clock on a timed-out
//! member's message, the "invites paused" tooltip on the server list, and the
//! Mod View menu item. Here the clock is a badge on the author line (Yapfast's
//! member list already draws its own clock for everyone), read from the open member list (`people.members`,
//! `timed_out_until`), and the invites line is the server tile's tooltip, read
//! from `servers.details` (`invites_paused_until`, `invites_disabled`,
//! `age_restricted`, `mfa`). Yapfast draws its own clock for a moderator, so by
//! default nothing is added where it already shows.

use std::collections::{HashMap, HashSet, VecDeque};

use kit::rail::{self, PlaceMark, Spot};
use kit::scope::Picker;
use kit::server::{ServerAbout, about_answer};
use kit::text::discord_id;
use kit::{AuthorBadge, Decorate, DecorateRequest, Decoration, Host, MemberBadge, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const MINUTE: u64 = 60_000;
/// The open server is not read again sooner than this.
const OPEN_AGAIN: u64 = 30_000;
/// Servers read per tick while the tiles fill.
const PER_TICK: usize = 5;
/// Discord's Administrator and Moderate Members permission bits.
const ADMINISTRATOR: u64 = 1 << 3;
const MODERATE_MEMBERS: u64 = 1 << 40;

/// The page's sections.
pub const SECTIONS: &[(&str, &[&str])] = &[
    ("Timeouts", &["show_timeouts", "timeout_words", "timeouts_for_moderators"]),
    ("Server tiles", &["show_invites_paused", "paused_format", "rail_badge", "show_age_restricted", "show_mfa", "refresh_minutes"]),
];

/// The settings that change what a server's tile says.
const TILE_SETTINGS: [&str; 5] = ["show_invites_paused", "paused_format", "rail_badge", "show_age_restricted", "show_mfa"];

/// The time left, `2h 13m` (rounded up to the minute, two parts at most).
pub fn left(ms: u64) -> String {
    let minutes = ms.div_ceil(MINUTE).max(1);
    let (days, hours, minutes) = (minutes / 1440, minutes / 60 % 24, minutes % 60);
    let parts: Vec<(u64, &str)> = if days > 0 {
        vec![(days, "d"), (hours, "h")]
    } else if hours > 0 {
        vec![(hours, "h"), (minutes, "m")]
    } else {
        vec![(minutes, "m")]
    };
    parts.into_iter().filter(|(n, _)| *n > 0).map(|(n, unit)| format!("{n}{unit}")).collect::<Vec<_>>().join(" ")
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
const DAY_MS: i64 = 86_400_000;

/// When it ends in this computer's time: `14:05` today, `3 Dec 14:05` on another day.
pub fn ends(until: u64, now: u64, offset_minutes: i64) -> String {
    let local = |ms: u64| ms as i64 + offset_minutes * 60_000;
    let (end, today) = (local(until), local(now));
    let minutes = end.div_euclid(60_000);
    let clock = format!("{:02}:{:02}", minutes.div_euclid(60).rem_euclid(24), minutes.rem_euclid(60));
    let day = end.div_euclid(DAY_MS);
    if day == today.div_euclid(DAY_MS) {
        return clock;
    }
    let (_, month, date) = civil(day);
    format!("{date} {} {clock}", MONTHS[(month - 1) as usize])
}

/// The bare Discord id in a Yapfast id such as `discord:123`.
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

/// Whether the account may time members out in a server, from its permission bits.
pub fn may_time_out(permissions: &str) -> bool {
    let bits: u64 = permissions.parse().unwrap_or(0);
    bits & (ADMINISTRATOR | MODERATE_MEMBERS) != 0
}

/// What a server's tooltip says, and its pill, for the facts the settings ask for.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Tile {
    pub lines: Vec<String>,
    /// The pill's words and tone, when the badge is on and invites are paused or off.
    pub pill: Option<(&'static str, &'static str)>,
}

pub struct TileLook<'a> {
    pub invites: bool,
    pub format: &'a str,
    pub badge: bool,
    pub age: bool,
    pub mfa: bool,
    pub offset_minutes: i64,
}

pub fn tile(about: &ServerAbout, now: u64, look: &TileLook) -> Tile {
    let mut out = Tile::default();
    if look.invites {
        if about.invites_disabled {
            out.lines.push("Invites are off".to_owned());
            out.pill = Some(("Off", "danger"));
        } else if let Some(until) = about.invites_paused_until.filter(|until| *until > now) {
            out.lines.push(if look.format == "left" {
                format!("Invites paused, {} left", left(until - now))
            } else {
                format!("Invites paused until {}", ends(until, now, look.offset_minutes))
            });
            out.pill = Some(("Paused", "warning"));
        }
    }
    if look.age && about.age_restricted {
        out.lines.push("Age-restricted".to_owned());
    }
    if look.mfa && about.mfa {
        out.lines.push("Two-factor authentication needed for moderators".to_owned());
    }
    if !look.badge {
        out.pill = None;
    }
    out
}

#[derive(Default)]
struct HiddenThings {
    host: Host,
    started: bool,
    picker: Picker,
    offset_minutes: i64,
    /// The open conversation's timed-out members, by Discord id.
    until: HashMap<String, u64>,
    now: u64,
    /// The open server, and whether the account may time members out there.
    server: String,
    moderator: HashMap<String, bool>,
    about: HashMap<String, ServerAbout>,
    servers: Vec<String>,
    queue: VecDeque<String>,
    asked: HashSet<String>,
    read_at: u64,
    /// The tile settings' values at the last server read, so only a real change reads again.
    tile_seen: String,
    /// When each server's details were last asked for.
    read_for: HashMap<String, u64>,
}

impl HiddenThings {
    fn start(&mut self) {
        if self.started {
            return;
        }
        self.started = true;
        self.host.load(MANIFEST);
        self.host.read_all();
        self.picker.load(&self.host);
        if let Some(HostReturn::Ok(locale)) = self.host.ask(method::APP_LOCALE, json!({}), "locale") {
            self.offset_minutes = locale["utc_offset_minutes"].as_i64().unwrap_or(0);
        }
        self.read_members();
        let _ = yapfast_pdk::timers::every(MINUTE, "tick");
        let _ = yapfast_pdk::timers::every(5 * MINUTE, "tiles");
        self.read_servers();
        self.page();
    }

    fn read_servers(&mut self) {
        if let Some(answer) = self.host.ask(method::SERVERS_LIST, json!({}), "servers") {
            self.reply("servers", answer);
        }
    }

    fn read_about(&mut self, id: &str) {
        self.read_for.insert(id.to_owned(), kit::now_ms());
        let tag = format!("about:{id}");
        if let Some(answer) = self.host.ask(method::SERVERS_DETAILS, json!({ "server": id }), &tag) {
            self.reply(&tag, answer);
        }
    }

    fn queue_all(&mut self) {
        self.read_at = kit::now_ms();
        self.tile_seen = self.tile_state();
        self.asked.clear();
        for id in self.servers.clone() {
            if self.wants_tiles() && self.asked.insert(id.clone()) {
                self.queue.push_back(id);
            }
        }
        self.pump();
    }

    fn pump(&mut self) {
        for _ in 0..PER_TICK {
            let Some(id) = self.queue.pop_front() else { break };
            self.read_about(&id);
        }
        if !self.queue.is_empty() {
            let _ = yapfast_pdk::timers::after(400, "pump");
        }
    }

    fn tile_state(&self) -> String {
        TILE_SETTINGS.iter().map(|key| format!("{key}={}{};", self.host.boolean(key), self.host.string(key))).collect()
    }

    fn wants_tiles(&self) -> bool {
        self.host.boolean("show_invites_paused") || self.host.boolean("show_age_restricted") || self.host.boolean("show_mfa")
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        if self.picker.answered(tag, &answer) {
            self.page();
        }
        if tag == "servers" {
            if let HostReturn::Ok(Value::Array(list)) = answer {
                self.servers = list.iter().filter_map(|s| s["id"].as_str()).map(|id| discord_id(id).unwrap_or(id).to_owned()).collect();
                // The list carries what the account may do in each server: known before any details are read.
                for server in &list {
                    if let (Some(id), Some(permissions)) = (server["id"].as_str(), server["permissions"].as_str()) {
                        self.moderator.insert(discord_id(id).unwrap_or(id).to_owned(), may_time_out(permissions));
                    }
                }
                if self.wants_tiles() {
                    self.queue_all();
                }
            }
        } else if let Some(id) = tag.strip_prefix("about:") {
            // A server that can't be read (left, or not allowed) just has no tile.
            if let Some(about) = about_answer(&answer) {
                self.moderator.insert(id.to_owned(), may_time_out(&about.permissions));
                self.about.insert(id.to_owned(), about);
                self.mark(id);
            }
        } else if tag == "members"
            && let HostReturn::Ok(members) = answer
        {
            self.absorb_members(&members);
        }
    }

    fn look(&self) -> TileLook<'_> {
        // Held by the caller: strings are read per call, cheap (kept settings).
        TileLook {
            invites: self.host.boolean("show_invites_paused"),
            format: "",
            badge: self.host.boolean("rail_badge"),
            age: self.host.boolean("show_age_restricted"),
            mfa: self.host.boolean("show_mfa"),
            offset_minutes: self.offset_minutes,
        }
    }

    fn mark(&self, id: &str) {
        let Some(about) = self.about.get(id) else { return };
        let format = self.host.string("paused_format");
        let look = TileLook { format: &format, ..self.look() };
        let made = if self.picker.scope.covers(&format!("discord:{id}:0")) { tile(about, kit::now_ms(), &look) } else { Tile::default() };
        if made.lines.is_empty() {
            rail::clear(Spot::Server, id).call();
            return;
        }
        let mut mark = PlaceMark::server(id).tooltip(&made.lines.join("\n"));
        if let Some((words, tone)) = made.pill {
            mark = mark.badge(MemberBadge::new(words, tone));
        }
        mark.send();
    }

    fn remark(&self) {
        if !self.wants_tiles() {
            let _ = rail::clear_list(Spot::Server).call();
            return;
        }
        for id in self.about.keys() {
            self.mark(id);
        }
    }

    fn read_members(&mut self) -> bool {
        self.now = kit::now_ms();
        let found = match self.host.ask(method::PEOPLE_MEMBERS, json!({}), "members") {
            Some(HostReturn::Ok(members)) => timeouts(&members),
            _ => HashMap::new(),
        };
        self.set_timeouts(found)
    }

    fn absorb_members(&mut self, members: &Value) {
        self.now = kit::now_ms();
        let found = timeouts(members);
        if self.set_timeouts(found) {
            self.redraw();
        }
    }

    fn set_timeouts(&mut self, found: HashMap<String, u64>) -> bool {
        let now = self.now;
        let found: HashMap<String, u64> = found.into_iter().filter(|(_, until)| *until > now).collect();
        let changed = found != self.until;
        self.until = found;
        changed
    }

    fn redraw(&self) {
        if self.host.boolean("show_timeouts") {
            kit::redecorate();
        }
    }

    /// Whether the clock is wanted for this server: not where Yapfast draws its own.
    fn wanted_in(&self, server: &str) -> bool {
        self.host.boolean("timeouts_for_moderators") || !self.moderator.get(server).copied().unwrap_or(false)
    }

    fn page(&self) {
        let mut rows = vec![ui::row([ui::muted("Shows what Discord keeps for moderators: the timeout clock and a server's paused invites. It reads the open member list and each server's details; nothing is sent.")])];
        rows.extend(kit::form::sections(SECTIONS));
        rows.push(ui::row([ui::caption("Servers")]));
        rows.extend(self.picker.rows("Where the clock and the tiles show. A server counts for all its channels."));
        ui::set_slot("settings.page", ui::tree(rows));
    }
}

impl Decorate for HiddenThings {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        if self.until.is_empty() || !self.host.boolean("show_timeouts") || !self.picker.scope.covers(&request.room) {
            return None;
        }
        let server = kit::text::room_parts(&request.room).map(|(server, _)| server.to_owned()).unwrap_or_default();
        if !self.wanted_in(&server) {
            return None;
        }
        let until = *self.until.get(bare(&request.author))?;
        if until <= self.now {
            return None;
        }
        let tip = format!("Timed out until {}", ends(until, self.now, self.offset_minutes));
        let badge = if self.host.string("timeout_words") == "words" {
            AuthorBadge::new("Timed out", "warning").icon("clock").tip(&tip)
        } else {
            AuthorBadge::icon_only("clock", &tip, "warning")?
        };
        Decoration::author([badge]).into_answer()
    }
}

impl Plugin for HiddenThings {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.start();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        self.start();
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            self.redraw();
            // Only a tile setting changes what the servers say: the rest needs no new read.
            // The host also names settings that kept their value (on load, a page save): compare what they say.
            let named = TILE_SETTINGS.iter().any(|key| answers.settings.iter().any(|changed| changed == key));
            let tiles = named && self.tile_state() != self.tile_seen;
            if tiles && self.wants_tiles() {
                self.queue_all();
            }
            self.remark();
        }
        for (tag, answer) in answers.replies {
            self.reply(&tag, answer);
        }
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        self.start();
        match tag {
            "pump" => self.pump(),
            "tick" => {
                if self.read_members() {
                    self.redraw();
                }
            }
            "tiles" => {
                let every = self.host.string("refresh_minutes").parse::<u64>().unwrap_or(60).max(5) * MINUTE;
                if self.wants_tiles() && kit::now_ms().saturating_sub(self.read_at) >= every {
                    self.queue_all();
                }
                // A pause that ended comes off its tile.
                self.remark();
            }
            _ => {}
        }
        Ok(())
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        self.start();
        match event.kind().to_string().as_str() {
            "room_selected" => {
                self.server = event.payload()["server"].as_str().map(|s| bare(s).to_owned()).unwrap_or_default();
                self.until.clear();
                self.read_members();
                // The open server's details are read afresh, for its tile and for whether you moderate there.
                // (Not again within half a minute: the host can announce the same room more than once.)
                let fresh = self.read_for.get(&self.server).is_some_and(|at| kit::now_ms().saturating_sub(*at) < OPEN_AGAIN);
                if !self.server.is_empty() && !fresh && (self.wants_tiles() || !self.moderator.contains_key(&self.server)) {
                    let server = self.server.clone();
                    self.read_about(&server);
                }
                self.redraw();
            }
            "member_join" | "member_leave" => {
                if self.read_members() {
                    self.redraw();
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        self.start();
        if let Input::Widget { slot, id, value, .. } = input
            && slot == "settings.page"
        {
            if id == "#opened" {
                self.picker.refresh(&mut self.host);
                self.page();
            } else if self.picker.input(&mut self.host, &id, &value) || self.picker.take_redraw() {
                self.page();
                self.remark();
                self.redraw();
            }
        }
    }
}

yapfast_plugin!(HiddenThings);
kit::export!(decorate: HiddenThings);

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_767_225_600_000; // 2026-01-01 00:00 UTC
    const HOUR: u64 = 60 * MINUTE;

    #[test]
    fn every_setting_is_in_a_section() {
        assert!(kit::form::missing(MANIFEST, SECTIONS).is_empty());
    }

    #[test]
    fn time_left_and_end() {
        assert_eq!(left(30_000), "1m");
        assert_eq!(left(2 * HOUR + 13 * MINUTE), "2h 13m");
        assert_eq!(left(3 * 24 * HOUR + 4 * HOUR), "3d 4h");
        assert_eq!(ends(NOW + 14 * HOUR + 5 * MINUTE, NOW, 0), "14:05");
        assert_eq!(ends(NOW + 2 * 24 * HOUR + HOUR, NOW, 0), "3 Jan 01:00");
        assert_eq!(ends(NOW + HOUR, NOW, -120), "23:00");
    }

    #[test]
    fn who_may_time_out() {
        assert!(may_time_out(&ADMINISTRATOR.to_string()));
        assert!(may_time_out(&MODERATE_MEMBERS.to_string()));
        assert!(!may_time_out("1024"));
        assert!(!may_time_out(""));
    }

    #[test]
    fn the_member_list_answer() {
        let members = json!([{ "id": "discord:500", "timed_out_until": NOW + HOUR }, { "id": "600" }, "odd"]);
        assert_eq!(timeouts(&members), HashMap::from([("500".to_owned(), NOW + HOUR)]));
        assert!(timeouts(&json!(true)).is_empty());
    }

    #[test]
    fn tiles() {
        let look = |format| TileLook { invites: true, format, badge: true, age: true, mfa: true, offset_minutes: 0 };
        let mut about = ServerAbout { invites_paused_until: Some(NOW + 2 * HOUR + 13 * MINUTE), age_restricted: true, mfa: true, ..ServerAbout::default() };
        let made = tile(&about, NOW, &look("date"));
        assert_eq!(made.lines, ["Invites paused until 02:13", "Age-restricted", "Two-factor authentication needed for moderators"]);
        assert_eq!(made.pill, Some(("Paused", "warning")));
        assert_eq!(tile(&about, NOW, &look("left")).lines[0], "Invites paused, 2h 13m left");
        assert_eq!(tile(&about, NOW + 3 * HOUR, &look("date")).lines.len(), 2, "an ended pause is gone");
        about.invites_disabled = true;
        let off = tile(&about, NOW, &look("date"));
        assert_eq!((off.lines[0].as_str(), off.pill), ("Invites are off", Some(("Off", "danger"))));
        let quiet = TileLook { invites: false, badge: false, age: false, mfa: false, ..look("date") };
        assert!(tile(&about, NOW, &quiet).lines.is_empty());
        assert_eq!(tile(&about, NOW, &TileLook { badge: false, ..look("date") }).pill, None);
    }
}
