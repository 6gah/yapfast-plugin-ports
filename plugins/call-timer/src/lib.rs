//! Call Timer: how long each person has been in a voice channel, as a badge on
//! their own row under the channel in the sidebar.
//!
//! Re-implemented from the behaviour of BetterDiscord's AllCallTimeCounter
//! (which hangs a timer next to each name in the voice channel list, in every
//! server's voice channels, not only your own) and Vencord's and Equicord's
//! CallTimer (GPL-3.0); no code of them is used. Yapfast's own voice dock
//! already shows your time in the call, so your own row is never badged.
//!
//! Who is where comes from `voice_join` and `voice_leave` (every voice channel
//! the sidebar lists) plus one `rooms.list` at the start for who is already
//! there; each person's badge is a `ui.mark_row` with `person`, re-sent only
//! when its words changed.

use std::collections::HashMap;

use kit::look::BadgeLook;
use kit::rows::RowMark;
use kit::{Clock, Host, MemberBadge, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// The most `ui.mark_row` calls one tick makes, takings-away and marks together. Yapfast refuses a plugin that
/// makes more than 1024 host calls in a second, and keeps at most 4096 row marks
/// in all; the rest of a very busy list waits for the next tick.
const MOST_PER_TICK: usize = 500;

/// The most people timed at once (Yapfast's row marks, for all plugins, are
/// 4096 in all, and a new one past that is dropped).
const MOST_TRACKED: usize = 3500;

/// A time as the original writes it. `stopwatch` is Vencord's and Equicord's
/// `30:23:00:42` (BetterDiscord's `HH:mm:ss`), `human` `30d 23h 0m 42s`.
/// Without `seconds` the time stops at the minute.
pub fn format(ms: u64, style: &str, seconds: bool) -> String {
    let (d, h) = (ms / 86_400_000, ms % 86_400_000 / 3_600_000);
    let (m, s) = (ms % 3_600_000 / 60_000, ms % 60_000 / 1000);
    let human = style == "human";
    let number = |n: u64| if human { n.to_string() } else { format!("{n:02}") };
    let unit = |u: &'static str| if human { u } else { "" };
    let delim = if human { " " } else { ":" };
    let mut res = String::new();
    if d > 0 {
        res += &format!("{d}{}{delim}", unit("d"));
    }
    if h > 0 || !res.is_empty() || !seconds {
        res += &format!("{}{}{delim}", number(h), unit("h"));
    }
    if m > 0 || !res.is_empty() || !human || !seconds {
        res += &format!("{}{}", number(m), unit("m"));
    }
    if seconds && (m > 0 || !res.is_empty() || !human) {
        res += delim;
    }
    if seconds {
        res += &format!("{}{}", number(s), unit("s"));
    }
    res
}

/// One person in one voice channel: when they were first seen there, and the
/// badge last put on their row.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    pub since: u64,
    /// What is marked now: empty before the first mark.
    pub key: String,
}

#[derive(Default)]
struct Timer {
    host: Host,
    clock: Clock,
    /// Everyone timed, by voice channel and person, as the sidebar names them.
    seen: HashMap<(String, String), Seen>,
    ticking: bool,
    /// Where the next tick starts when more rows changed than it may mark.
    cursor: usize,
    /// Rows to take the badge from, waiting for a tick with calls to spare.
    gone: Vec<(String, String)>,
}

impl Timer {
    fn interval(&self) -> u64 {
        if self.host.boolean("show_seconds") { 1000 } else { 5000 }
    }

    fn arm(&mut self) {
        if !self.seen.is_empty() {
            let _ = timers::cancel("tick");
            let _ = timers::every(self.interval(), "tick");
            self.ticking = true;
        } else if self.ticking {
            let _ = timers::cancel("tick");
            self.ticking = false;
        }
    }

    /// The badge of a time, and the words that tell whether it changed.
    fn badge(&self, since: u64, now: u64) -> (MemberBadge, String) {
        let time = format(now.saturating_sub(since), &self.host.string("format"), self.host.boolean("show_seconds"));
        if self.host.boolean("show_without_hover") {
            (MemberBadge::new(&time, "muted").look(BadgeLook::Plain), time)
        } else {
            (MemberBadge::new("", "muted").icon("clock").tooltip(&time), format!("clock:{time}"))
        }
    }

    /// Puts the person's badge on their row when its words are not what is there.
    fn mark(&mut self, room: &str, person: &str, now: u64) -> bool {
        let Some(seen) = self.seen.get(&(room.to_owned(), person.to_owned())) else { return false };
        let (badge, key) = self.badge(seen.since, now);
        if seen.key == key {
            return false;
        }
        RowMark::person(room, person).badge(badge).send();
        if let Some(seen) = self.seen.get_mut(&(room.to_owned(), person.to_owned())) {
            seen.key = key;
        }
        true
    }

    /// Someone is in a server's voice channel from `at` (kept if already there).
    fn came(&mut self, room: &str, person: &str, at: u64) {
        if person.is_empty() || kit::text::room_parts(room).is_none_or(|(server, _)| server == "@me") {
            // The original times a server's voice channels only.
            return;
        }
        let key = (room.to_owned(), person.to_owned());
        if !self.seen.contains_key(&key) {
            if self.seen.len() >= MOST_TRACKED {
                return;
            }
            self.seen.insert(key, Seen { since: at, key: String::new() });
        }
        if !self.ticking {
            self.arm();
        }
    }

    /// Someone left: their time and their badge go.
    fn went(&mut self, room: &str, person: &str) {
        if self.seen.remove(&(room.to_owned(), person.to_owned())).is_some() {
            self.gone.push((room.to_owned(), person.to_owned()));
            if self.seen.is_empty() {
                self.arm();
            }
        }
    }

    /// Takes badges away and marks the rows whose words changed, at most
    /// [`MOST_PER_TICK`] calls in all.
    fn tick(&mut self, now: u64) {
        let mut sent = 0;
        while sent < MOST_PER_TICK {
            let Some((room, person)) = self.gone.pop() else { break };
            // Back in the same channel since: the new badge is marked below.
            if !self.seen.contains_key(&(room.clone(), person.clone())) {
                RowMark::person(&room, &person).send();
                sent += 1;
            }
        }
        let mut keys: Vec<(String, String)> = self.seen.keys().cloned().collect();
        keys.sort();
        if keys.is_empty() {
            return;
        }
        let start = self.cursor % keys.len();
        keys.rotate_left(start);
        let mut at = 0;
        for (room, person) in &keys {
            if sent >= MOST_PER_TICK {
                break;
            }
            at += 1;
            if self.mark(room, person, now) {
                sent += 1;
            }
        }
        self.cursor = if sent >= MOST_PER_TICK { start + at } else { 0 };
    }

    /// Everyone in the sidebar's voice channels at the start counts from now,
    /// as the original counts from when it first sees them.
    fn rooms(&mut self, list: &[Value]) {
        let now = self.clock.read();
        for room in list {
            let id = room["id"].as_str().unwrap_or_default();
            for person in room["voice"].as_array().into_iter().flatten() {
                if person["own"].as_bool().unwrap_or(false) {
                    continue;
                }
                if let Some(who) = person["id"].as_str() {
                    self.came(id, who, now);
                }
            }
        }
    }

    fn page(&self) {
        let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
        let mut rows = ui::group("Format", [form(&["format", "show_seconds"])]);
        rows.extend(ui::group("Everyone in a voice channel", [form(&["show_without_hover"])]));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        if let ("rooms", HostReturn::Ok(Value::Array(list))) = (tag, answer) {
            self.rooms(&list);
            let now = self.clock.read();
            self.tick(now);
        }
    }
}

impl Plugin for Timer {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        if let Some(answer) = self.host.ask(method::ROOMS_LIST, json!({}), "rooms") {
            self.reply("rooms", answer);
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
            // A changed setting words every badge again, and may change the tick.
            for seen in self.seen.values_mut() {
                seen.key.clear();
            }
            self.arm();
            let now = self.clock.read();
            self.tick(now);
        }
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag == "tick" {
            let now = self.clock.read();
            self.tick(now);
        }
        Ok(())
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        let at = event.at();
        self.clock.see(at);
        let payload = event.payload();
        let person = payload["person"].as_str().unwrap_or_default().to_owned();
        let room = payload["room"].as_str().unwrap_or_default().to_owned();
        // Your own row is Yapfast's dock's time.
        if event.is_own() {
            return Ok(());
        }
        match event.kind().to_string().as_str() {
            "voice_join" => self.came(&room, &person, at),
            "voice_leave" => self.went(&room, &person),
            _ => return Ok(()),
        }
        self.tick(at);
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        if let Input::Widget { slot, id, .. } = input
            && slot == "settings.page"
            && id == "#opened"
        {
            self.page();
        }
    }
}

yapfast_plugin!(Timer);

#[cfg(test)]
mod tests {
    use super::format;

    const DAY: u64 = 86_400_000;

    #[test]
    fn stopwatch_is_vencords() {
        assert_eq!(format(42_000, "stopwatch", true), "00:42");
        assert_eq!(format(3_600_000 + 42_000, "stopwatch", true), "01:00:42");
        assert_eq!(format(30 * DAY + 23 * 3_600_000 + 42_000, "stopwatch", true), "30:23:00:42");
        assert_eq!(format(61_000, "stopwatch", true), "01:01");
    }

    #[test]
    fn human_drops_what_is_empty() {
        assert_eq!(format(42_000, "human", true), "42s");
        assert_eq!(format(5 * 60_000 + 3000, "human", true), "5m 3s");
        assert_eq!(format(30 * DAY + 23 * 3_600_000 + 42_000, "human", true), "30d 23h 0m 42s");
    }

    #[test]
    fn without_seconds_it_stops_at_the_minute() {
        assert_eq!(format(5 * 60_000 + 3000, "human", false), "0h 5m");
        assert_eq!(format(5 * 60_000 + 3000, "stopwatch", false), "00:05");
        assert_eq!(format(3_700_000, "stopwatch", false), "01:01");
    }
}
