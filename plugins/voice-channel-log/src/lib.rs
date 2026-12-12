//! Voice Channel Log: what happened in the call you are in, kept per channel.
//!
//! Re-implemented from the behaviour of Equicord's VoiceChannelLog (GPL-3.0);
//! no code of it is used. Each `voice_state` event carries the whole call; the
//! log is the difference between one state and the next.

use std::collections::{BTreeMap, HashSet};

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// Channels whose logs are kept at all.
const CHANNELS: usize = 12;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Person {
    pub name: String,
    pub muted: bool,
    pub deafened: bool,
    pub server_muted: bool,
    pub video: bool,
    pub streaming: bool,
    pub own: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Call {
    pub room: Option<String>,
    pub name: String,
    pub people: BTreeMap<String, Person>,
}

impl Call {
    pub fn read(value: &Value) -> Call {
        let flag = |p: &Value, k: &str| p[k].as_bool().unwrap_or(false);
        let people = value["people"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|p| {
                let id = p["id"].as_str()?.to_owned();
                Some((id, Person {
                    name: p["name"].as_str().unwrap_or_default().to_owned(),
                    muted: flag(p, "muted"),
                    deafened: flag(p, "deafened"),
                    server_muted: flag(p, "server_muted"),
                    video: flag(p, "video"),
                    streaming: flag(p, "streaming"),
                    own: flag(p, "own"),
                }))
            })
            .collect();
        Call {
            room: value["room"].as_str().map(str::to_owned),
            name: value["name"].as_str().unwrap_or_default().to_owned(),
            people,
        }
    }
}

/// Which kind of line a change is, for the settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Join,
    Mute,
    Server,
    Camera,
    Stream,
}

/// What changed between two states of the same call: (kind, who, what, was it you).
pub fn changes(before: &Call, after: &Call) -> Vec<(Kind, String, String, bool)> {
    let mut out = Vec::new();
    let name = |p: &Person, id: &str| if p.name.is_empty() { id.to_owned() } else { p.name.clone() };
    if before.room != after.room {
        if after.room.is_some() {
            out.push((Kind::Join, "You".to_owned(), "Joined the channel".to_owned(), true));
            for (id, p) in after.people.iter().filter(|(_, p)| !p.own) {
                out.push((Kind::Join, name(p, id), "Was already in the channel".to_owned(), false));
            }
        }
        return out;
    }
    for (id, p) in &after.people {
        let who = name(p, id);
        match before.people.get(id) {
            None => out.push((Kind::Join, who, "Joined the channel".to_owned(), p.own)),
            Some(was) => {
                for (kind, now, then, on, off) in [
                    (Kind::Mute, p.muted, was.muted, "Muted", "Unmuted"),
                    (Kind::Mute, p.deafened, was.deafened, "Deafened", "Undeafened"),
                    (Kind::Server, p.server_muted, was.server_muted, "Server muted", "Server unmuted"),
                    (Kind::Camera, p.video, was.video, "Turned on camera", "Turned off camera"),
                    (Kind::Stream, p.streaming, was.streaming, "Started screensharing", "Stopped screensharing"),
                ] {
                    if now != then {
                        out.push((kind, who.clone(), (if now { on } else { off }).to_owned(), p.own));
                    }
                }
            }
        }
    }
    for (id, p) in &before.people {
        if !after.people.contains_key(id) {
            out.push((Kind::Join, name(p, id), "Left the channel".to_owned(), p.own));
        }
    }
    out
}

/// Discord's compact time, `3:56 AM`, for a Unix time in milliseconds,
/// `offset` minutes east of UTC.
pub fn clock(ms: u64, offset: i64) -> String {
    let secs = (ms / 1000) as i64 + offset * 60;
    let day = secs.rem_euclid(86_400);
    let (hour, minute) = (day / 3600, day % 3600 / 60);
    format!("{}:{minute:02} {}", if hour % 12 == 0 { 12 } else { hour % 12 }, if hour < 12 { "AM" } else { "PM" })
}

/// The picture that goes with what an entry says, as Yapfast's own icons: arrows for joins and
/// leaves, a slashed microphone or speaker, a camera, a screen.
pub fn event_icon(what: &str) -> &'static str {
    let what = what.to_lowercase();
    if what.starts_with("left") {
        "chevron-left"
    } else if what.contains("deafen") {
        "volume-off"
    } else if what.contains("mute") {
        "mic-off"
    } else if what.contains("camera") {
        "image"
    } else if what.contains("screenshar") {
        "eye"
    } else {
        "chevron-right"
    }
}

/// How far into the call an entry is, as the original words it
/// (`formatElapsedTime`): `start of call`, `12m into the call`,
/// `1h 2m into the call`.
pub fn elapsed(start: u64, at: u64) -> Option<String> {
    let minutes = at.checked_sub(start)? / 60_000;
    Some(match (minutes / 60, minutes % 60) {
        (0, 0) => "start of call".to_owned(),
        (0, m) => format!("{m}m into the call"),
        (h, m) => format!("{h}h {m}m into the call"),
    })
}

/// The date over a day's entries, as the original's separators write it
/// (JavaScript's `toDateString`): `Mon Nov 23 2026`.
pub fn date(ms: u64, offset: i64) -> String {
    let days = ((ms / 1000) as i64 + offset * 60).div_euclid(86_400);
    // Howard Hinnant's days-to-civil.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    const DAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    format!("{} {} {day:02} {year}", DAYS[days.rem_euclid(7) as usize], MONTHS[(month - 1) as usize])
}

/// One logged change: when, who and what, as the original's rows show it.
/// Logs kept before this were one line each, which still read.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
pub enum Entry {
    Full(u64, String, String),
    Line(u64, String),
}

impl Entry {
    pub fn at(&self) -> u64 {
        match self {
            Entry::Full(at, ..) | Entry::Line(at, _) => *at,
        }
    }
}

type Logs = BTreeMap<String, (String, Vec<Entry>)>;

#[derive(Default)]
struct Log {
    host: Host,
    call: Call,
    /// The channel whose log the dialog shows, for its Clear logs.
    shown: Option<String>,
    /// The people you blocked, for Ignore Blocked Users.
    blocked: HashSet<String>,
}

impl Log {
    /// Minutes east of UTC for the times shown: the system's, as Yapfast
    /// tells it (`utc_offset_minutes` in its `app` answers), unless the
    /// person set their own.
    fn offset_minutes(&self) -> i64 {
        if self.host.boolean("system_time") {
            for method in ["app.locale", "app.version"] {
                if let Ok(yapfast_pdk::call::HostReturn::Ok(answer)) = yapfast_pdk::call::send(method, yapfast_pdk::json::json!({}))
                    && let Some(minutes) = answer["utc_offset_minutes"].as_i64()
                {
                    return minutes;
                }
            }
        }
        self.host.integer("offset") * 60
    }

    fn wanted(&self, kind: Kind, own: bool) -> bool {
        if own && !self.host.boolean("self") {
            return false;
        }
        self.host.boolean(match kind {
            Kind::Join => "joins",
            Kind::Mute => "mutes",
            Kind::Server => "server",
            Kind::Camera => "camera",
            Kind::Stream => "stream",
        })
    }

    /// Reads who you blocked, when Ignore Blocked Users is on.
    fn read_blocked(&mut self) {
        if !self.host.boolean("ignore_blocked") {
            return;
        }
        if let Some(answer) = self.host.ask(method::PEOPLE_BLOCKED, json!({}), "blocked") {
            self.reply("blocked", answer);
        }
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        if let ("blocked", HostReturn::Ok(Value::Array(people))) = (tag, answer) {
            self.blocked = people.iter().filter_map(|person| person["id"].as_str().map(str::to_owned)).collect();
            // Taken out of the call already seen too, so they don't read as leaving.
            let call = std::mem::take(&mut self.call);
            self.call = self.seen(call);
        }
    }

    /// The call as the log sees it: without the people you blocked when
    /// Ignore Blocked Users is on, so their joins and changes aren't logged.
    fn seen(&self, mut call: Call) -> Call {
        if self.host.boolean("ignore_blocked") {
            call.people.retain(|id, person| person.own || !self.blocked.contains(id));
        }
        call
    }

    /// The settings page: the original's settings, then the port's own.
    fn draw_page() {
        let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
        let mut rows = ui::group("Logging", [form(&["joins", "server", "camera", "stream", "ignore_blocked", "system_time", "offset"])]);
        rows.extend(ui::group("Added in this port", [form(&["mutes", "self", "most"])]));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn logs(&self) -> Logs {
        self.host.get("logs").unwrap_or_default()
    }

    /// The original's log: "<channel> logs", each entry a row with the
    /// person and what they did, the time at its end, a date over each day,
    /// and Clear logs at the bottom.
    fn show(&mut self, room: Option<&str>) -> Reply {
        let logs = self.logs();
        let room = room.map(str::to_owned).or_else(|| self.host.get::<String>("last"));
        let Some((room, (name, entries))) = room.and_then(|room| logs.get(&room).map(|log| (room, log))) else {
            return Reply::notice("Nothing logged yet: join a voice channel first");
        };
        self.shown = Some(room);
        let offset = self.offset_minutes();
        // A dialog takes 256 rows and cells; each entry is a row of two.
        const SHOWN: usize = 70;
        let mut tree = vec![ui::row([ui::title(&format!("{name} logs"))])];
        if entries.len() > SHOWN {
            tree.push(ui::row([ui::muted(&format!("The newest {SHOWN} of {} entries", entries.len()))]));
        }
        if entries.is_empty() {
            tree.push(ui::row([ui::empty_state("", "No logs to display.", "")]));
        }
        let mut day = String::new();
        // When you joined the call an entry belongs to, for how far into it
        // the entry is: your own "Joined the channel" starts one.
        let mut start: Option<u64> = None;
        for entry in &entries[..entries.len().saturating_sub(SHOWN)] {
            if let Entry::Full(at, who, what) = entry
                && who == "You"
                && what == "Joined the channel"
            {
                start = Some(*at);
            }
        }
        for entry in &entries[entries.len().saturating_sub(SHOWN)..] {
            let at = entry.at();
            let today = date(at, offset);
            if today != day {
                tree.push(ui::row([ui::caption(&today)]));
                day = today;
            }
            let (who, what) = match entry {
                Entry::Full(_, who, what) => (who.as_str(), what.as_str()),
                Entry::Line(_, line) => (line.as_str(), ""),
            };
            if who == "You" && what == "Joined the channel" {
                start = Some(at);
            }
            // The time with how far into the call it is on a line under it, then the event's icon
            // last, so the icons stand in one column at the row's edge whatever the time's width.
            let stamp = ui::text(&clock(at, offset));
            let time = match start.and_then(|start| elapsed(start, at)) {
                Some(into) => ui::at_end(ui::grid(1, [ui::at_end(stamp.clone()), ui::at_end(ui::small(ui::muted(&into)))])),
                None => ui::at_end(stamp),
            };
            let icon = ui::glyph(event_icon(what), "muted");
            // Sized, so a person with no picture gets their initial, as the original's avatar column.
            let mut line = ui::list_row("", who, what, true, [time, icon]);
            line["width"] = json!(32);
            // The compact row (14 px name over 12 px words), so six entries and Clear logs fit the dialog.
            line["small"] = json!(true);
            tree.push(ui::row([line]));
        }
        tree.push(ui::end_buttons([ui::danger("clear", "Clear logs")]));
        ui::dialog(ui::tree(tree));
        Reply::None
    }

    /// Clear logs: forgets the shown channel's log.
    fn clear(&mut self) {
        let Some(room) = self.shown.clone() else { return };
        let mut logs = self.logs();
        if let Some(log) = logs.get_mut(&room) {
            log.1.clear();
            self.host.put("logs", &logs);
        }
        self.show(Some(&room));
    }
}

impl Plugin for Log {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.read_blocked();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        for (tag, answer) in answers.replies {
            self.reply(&tag, answer);
        }
        if answers.settings.iter().any(|key| key == "ignore_blocked") {
            self.read_blocked();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if event.kind().to_string() != "voice_state" {
            return Ok(());
        }
        let after = self.seen(Call::read(event.payload()));
        // The original's button over the call, which opens its log.
        if after.room.is_some() != self.call.room.is_some() {
            if after.room.is_some() {
                ui::set_slot("call.actions", ui::tree([ui::row([ui::icon_button("logs", "file", "Voice channel logs")])]));
            } else {
                ui::clear_slot("call.actions");
            }
        }
        let found = changes(&self.call, &after);
        self.call = after;
        let Some(room) = self.call.room.clone() else { return Ok(()) };
        let lines: Vec<(String, String)> = found
            .into_iter()
            .filter(|(kind, _, _, own)| self.wanted(*kind, *own))
            .map(|(_, who, what, _)| (who, what))
            .collect();
        if lines.is_empty() {
            return Ok(());
        }
        let mut logs = self.logs();
        let most = self.host.integer("most").max(20) as usize;
        let at = event.at();
        let entry = logs.entry(room.clone()).or_insert_with(|| (self.call.name.clone(), Vec::new()));
        entry.0 = self.call.name.clone();
        entry.1.extend(lines.into_iter().map(|(who, what)| Entry::Full(at, who, what)));
        let over = entry.1.len().saturating_sub(most);
        entry.1.drain(..over);
        while logs.len() > CHANNELS {
            let oldest = logs.iter().min_by_key(|(_, (_, entries))| entries.last().map_or(0, Entry::at)).map(|(k, _)| k.clone());
            match oldest {
                Some(key) if key != room => {
                    logs.remove(&key);
                }
                _ => break,
            }
        }
        self.host.put("logs", &logs);
        self.host.put("last", &room);
        Ok(())
    }

    fn command(&mut self, _ctx: &Context<'_>, command: Command) -> Result<Reply> {
        if command.name == "vclog-clear" {
            self.host.put("logs", &Logs::new());
            return Ok(Reply::notice("Voice logs cleared"));
        }
        let room = self.call.room.clone();
        Ok(self.show(room.as_deref()))
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Widget { slot, id, .. } if slot == "dialog" && id == "clear" => self.clear(),
            Input::Widget { slot, id, .. } if slot == "call.actions" && id == "logs" => {
                let room = self.call.room.clone();
                if let Reply::Notice(text) = self.show(room.as_deref()) {
                    ui::toast(&text);
                }
            }
            Input::Widget { slot, id, .. } if slot == "settings.page" && id == "#opened" => Self::draw_page(),
            Input::Dismissed { slot } if slot == "dialog" => self.shown = None,
            _ => {}
        }
    }
}

yapfast_plugin!(Log);

#[cfg(test)]
mod tests {
    use super::*;
    use yapfast_pdk::json::json;

    fn call(people: Value) -> Call {
        Call::read(&json!({ "room": "r", "name": "Lounge", "people": people }))
    }

    #[test]
    fn changes_between_states() {
        let before = call(json!([{ "id": "1", "name": "Ada", "own": true }, { "id": "2", "name": "Bob" }]));
        let after = call(json!([{ "id": "1", "name": "Ada", "own": true, "muted": true }, { "id": "3", "name": "Cy", "video": true }]));
        let found: Vec<(String, String)> = changes(&before, &after).into_iter().map(|(_, w, what, _)| (w, what)).collect();
        assert_eq!(found, vec![
            ("Ada".into(), "Muted".into()),
            ("Cy".into(), "Joined the channel".into()),
            ("Bob".into(), "Left the channel".into())
        ]);
    }

    #[test]
    fn dates_read_as_the_original_writes_them() {
        assert_eq!(date(0, 0), "Thu Jan 01 1970");
        assert_eq!(date(1_795_392_000_000, 0), "Mon Nov 23 2026");
        assert_eq!(date(1_795_392_000_000, -60), "Sun Nov 22 2026");
        let old: Logs = yapfast_pdk::json::from_value(json!({ "r": ["Lounge", [[5, "Bob joined"], [6, "Bob", "Left the channel"]]] })).unwrap();
        assert_eq!(old["r"].1, vec![Entry::Line(5, "Bob joined".into()), Entry::Full(6, "Bob".into(), "Left the channel".into())]);
    }

    #[test]
    fn clock_follows_the_offset() {
        assert_eq!(clock(0, 90), "1:30 AM");
        assert_eq!(clock(1_767_225_600_000, 0), "12:00 AM");
        assert_eq!(clock(1_767_225_600_000 + 3_661_000, 120), "3:01 AM");
        assert_eq!(clock(1_767_225_600_000, -60), "11:00 PM");
        assert_eq!(clock(1_767_225_600_000 + 12 * 3_600_000, 0), "12:00 PM");
        assert_eq!(clock(1_767_225_600_000 + 15 * 3_600_000 + 56 * 60_000, 0), "3:56 PM");
    }

    #[test]
    fn elapsed_reads_as_the_original_words_it() {
        assert_eq!(elapsed(1_000, 30_000).as_deref(), Some("start of call"));
        assert_eq!(elapsed(0, 12 * 60_000).as_deref(), Some("12m into the call"));
        assert_eq!(elapsed(0, 62 * 60_000).as_deref(), Some("1h 2m into the call"));
        assert_eq!(elapsed(5, 1), None);
    }
}
