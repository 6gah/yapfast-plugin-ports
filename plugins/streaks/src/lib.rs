//! Streaks: days in a row that you and someone in a DM both wrote.
//!
//! Re-implemented from the behaviour of Equicord's Streaks (GPL-3.0); no code
//! of it is used. The original keeps streaks on a server; this counts them
//! from the messages the plugin sees, in this computer's storage.

use std::collections::BTreeMap;

use kit::{Host, text, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::event::MessageView;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// Conversations kept; past it, the one written in longest ago goes. A
/// conversation keeps only the days its streak can still use, so this is room
/// for a long streak in each of them within the store.
const ROOMS: usize = 400;

/// day number -> (I wrote, someone else wrote)
type Days = BTreeMap<i64, (bool, bool)>;

#[derive(Default)]
struct Streaks {
    host: Host,
    /// The computer's clock, minutes east of UTC.
    offset_minutes: i64,
    rooms: Option<BTreeMap<String, Days>>,
    room: String,
    dirty: bool,
    /// room -> (my latest message, their latest message), as the surfaces name them.
    latest: BTreeMap<String, (String, String)>,
    /// person -> the DM with them, for their messages elsewhere.
    partners: Option<BTreeMap<String, String>>,
}

/// The day number of a Unix time in milliseconds, on a clock `offset_minutes`
/// east of UTC (the computer's, from `app.locale`).
pub fn day_of(ms: u64, offset_minutes: i64) -> i64 {
    ((ms / 1000) as i64 + offset_minutes * 60).div_euclid(86_400)
}

/// Forgets the days a streak can no longer use: everything before the last
/// day, short of yesterday, that wasn't written on by both. History read later
/// can only fill days after it, so nothing that could count is lost.
pub fn prune(days: &mut Days, today: i64) {
    let done = |d: i64| days.get(&d).is_some_and(|(me, them)| *me && *them);
    let mut day = today - 1;
    while done(day) {
        day -= 1;
    }
    let keep = days.split_off(&day);
    *days = keep;
}

/// The streak: consecutive days both wrote, ending today, or yesterday while
/// today is still to come. Also whether today is done.
pub fn streak(days: &Days, today: i64) -> (u32, bool) {
    let done = |d: i64| days.get(&d).is_some_and(|(me, them)| *me && *them);
    let today_done = done(today);
    let mut day = if today_done { today } else { today - 1 };
    let mut count = 0;
    while done(day) {
        count += 1;
        day -= 1;
    }
    (count, today_done)
}

fn tier(days: u32) -> (&'static str, &'static str) {
    match days {
        // The original's colours, as near as Yapfast's tones come: purple,
        // pink and violet in the accent, red for gold, and the oranges.
        100.. => ("Elite", "accent"),
        60.. => ("Diamond", "accent"),
        45.. => ("Platinum", "accent"),
        30.. => ("Gold", "danger"),
        14.. => ("Silver", "warning"),
        7.. => ("Bronze", "warning"),
        _ => ("", "warning"),
    }
}

impl Streaks {
    fn rooms(&mut self) -> &mut BTreeMap<String, Days> {
        if self.rooms.is_none() {
            self.rooms = Some(self.host.get("rooms").unwrap_or_default());
        }
        self.rooms.as_mut().expect("loaded above")
    }

    fn note(&mut self, room: &str, at: u64, own: bool) {
        self.read_offset();
        let day = day_of(at, self.offset_minutes);
        let days = self.rooms().entry(room.to_owned()).or_default();
        let flags = days.entry(day).or_default();
        let before = *flags;
        if own { flags.0 = true } else { flags.1 = true }
        let changed = *flags != before;
        self.dirty |= changed;
        while self.rooms().len() > ROOMS {
            let quietest = self
                .rooms()
                .iter()
                .filter(|(key, _)| key.as_str() != room)
                .min_by_key(|(_, days)| days.keys().next_back().copied().unwrap_or(i64::MIN))
                .map(|(key, _)| key.clone());
            match quietest {
                Some(key) => {
                    self.rooms().remove(&key);
                }
                None => break,
            }
        }
    }

    fn partners(&mut self) -> &mut BTreeMap<String, String> {
        if self.partners.is_none() {
            self.partners = Some(self.host.get("partners").unwrap_or_default());
        }
        self.partners.as_mut().expect("loaded above")
    }

    /// Remembers whose DM `room` is, from a message they wrote in it.
    fn partner(&mut self, room: &str, person: &str) {
        let id = text::person_id(person).to_owned();
        if self.partners().get(&id).map(String::as_str) != Some(room) {
            self.partners().insert(id, room.to_owned());
            let partners = self.partners().clone();
            self.host.put("partners", &partners);
        }
    }

    fn save(&mut self) {
        if self.dirty {
            self.dirty = false;
            let today = self.today();
            for days in self.rooms().values_mut() {
                prune(days, today);
            }
            let rooms = self.rooms().clone();
            self.host.put("rooms", &rooms);
            kit::redecorate();
        }
    }

    fn history(&mut self, room: &str, answer: HostReturn) {
        let HostReturn::Ok(Value::Array(messages)) = answer else { return };
        for message in messages {
            if let Ok(message) = yapfast_pdk::json::from_value::<MessageView>(message) {
                self.note(room, message.at, message.author.own);
                if !message.author.own {
                    self.partner(room, &message.author.id);
                }
                let latest = self.latest.entry(room.to_owned()).or_default();
                if message.author.own { latest.0 = message.id.clone() } else { latest.1 = message.id.clone() }
            }
        }
        self.dirty = true;
        self.save();
    }

    fn today(&self) -> i64 {
        day_of(kit::now_ms(), self.offset_minutes)
    }

    /// How far east of UTC the computer's clock is (`app.locale`, as Custom
    /// Timestamps reads it); kept when the application doesn't say.
    fn read_offset(&mut self) {
        if let Some(HostReturn::Ok(locale)) = self.host.ask(method::APP_LOCALE, json!({}), "locale")
            && let Some(minutes) = locale["utc_offset_minutes"].as_i64()
        {
            self.offset_minutes = minutes;
        }
    }
}

/// The plugin's page: the original's settings in its order, in sections.
fn draw_page() {
    let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
    let mut rows = ui::group("Where it shows", [form(&["own", "outside_dms", "every"])]);
    rows.extend(ui::group("Colours", [
        form(&["tiers"]),
        ui::row([ui::muted(
            "Yapfast draws a badge in one of its tones, so each tier takes the nearest tone to the original's colour: Elite #9b39fe, Diamond #f7409c, Platinum #856bfe, Gold #f75340, Silver #f57b0b, Bronze #b08d57, Default #f59e0b. They can't be changed yet.",
        )]),
    ]));
    rows.extend(ui::group("Counting", [form(&["min"])]));
    ui::set_slot("settings.page", ui::tree(rows));
}

impl kit::Decorate for Streaks {
    fn decorate(&mut self, request: kit::DecorateRequest) -> Option<Value> {
        if request.own && !self.host.boolean("own") {
            return None;
        }
        // Outside DMs, the streak of the DM with whoever wrote, on each of
        // their messages, when that is wanted.
        let room = if text::is_dm(&request.room) {
            request.room.clone()
        } else if self.host.boolean("outside_dms") && !request.own {
            self.partners().get(text::person_id(&request.author)).filter(|room| !room.is_empty())?.clone()
        } else {
            return None;
        };
        let elsewhere = room != request.room;
        // One line on their latest message is enough; the setting wants every one.
        if !elsewhere && !self.host.boolean("every") && self.latest.get(&request.room).is_none_or(|(mine, theirs)| {
            *(if request.own { mine } else { theirs }) != request.message
        }) {
            return None;
        }
        let today = self.today();
        let days = self.rooms().get(&room)?;
        let (count, today_done) = streak(days, today);
        if count < self.host.integer("min").max(1) as u32 {
            return None;
        }
        // The original's badge after the name: the flame and the count, in
        // the tier's colour while both wrote today and grey until then.
        let (_, tone) = tier(count);
        let tone = if !today_done {
            "muted"
        } else if self.host.boolean("tiers") {
            tone
        } else {
            "warning"
        };
        kit::Decoration::author([kit::AuthorBadge::new(&format!("🔥 {count}"), tone).tip(&format!("{count} day streak"))]).into_answer()
    }
}

impl Plugin for Streaks {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // A decoration has 16 ms: what it reads is read now, in activate's two seconds.
        self.host.read_all();
        self.read_offset();
        self.rooms();
        // An older version also kept each partner under their name ("n:<name>").
        let stale = self.partners().keys().any(|key| key.starts_with("n:"));
        if stale {
            self.partners().retain(|key, _| !key.starts_with("n:"));
            let partners = self.partners().clone();
            self.host.put("partners", &partners);
        }
        draw_page();
        // The open conversation comes as a `room_selected` (start: true) to a
        // plugin that starts while one is open.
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
        let touched = answers.touched();
        for (tag, answer) in answers.replies {
            if let Some(room) = tag.strip_prefix("history:") {
                self.history(room, answer);
            }
        }
        if touched {
            kit::redecorate();
        }
    }

    fn deactivate(&mut self, _ctx: &Context<'_>) -> Result<Option<String>> {
        self.save();
        Ok(None)
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        match &event {
            Event::RoomSelected(_) => {
                self.room = event.room().unwrap_or_default().to_owned();
                if text::is_dm(&self.room) {
                    let room = self.room.clone();
                    if let Some(answer) = self.host.ask(method::MESSAGES_HISTORY, json!({ "room": room, "limit": 100 }), &format!("history:{room}")) {
                        self.history(&room, answer);
                    }
                }
            }
            Event::MessageCreate(_) => {
                if let Some(message) = event.message()
                    && text::is_dm(&message.room)
                {
                    self.note(&message.room, message.at, message.author.own);
                    if !message.author.own {
                        self.partner(&message.room, &message.author.id);
                    }
                    let latest = self.latest.entry(message.room.clone()).or_default();
                    if message.author.own { latest.0 = message.id.clone() } else { latest.1 = message.id.clone() }
                    self.dirty = true;
                    self.save();
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn command(&mut self, _ctx: &Context<'_>, command: Command) -> Result<Reply> {
        let room = command.room.clone().unwrap_or_else(|| self.room.clone());
        let today = self.today();
        let Some(days) = self.rooms().get(&room) else {
            return Ok(Reply::notice("No streak here yet"));
        };
        let (count, today_done) = streak(days, today);
        Ok(Reply::notice(match (count, today_done) {
            (0, _) => "No streak here yet".to_owned(),
            (n, true) => format!("🔥 {n} days in a row, and today is done"),
            (n, false) => format!("🔥 {n} days in a row; write to each other today to keep it going"),
        }))
    }
}

yapfast_plugin!(Streaks);
kit::export!(decorate: Streaks);

#[cfg(test)]
mod tests {
    use super::*;

    fn days(list: &[(i64, bool, bool)]) -> Days {
        list.iter().map(|(d, a, b)| (*d, (*a, *b))).collect()
    }

    #[test]
    fn streaks_count_days_both_wrote() {
        let both = days(&[(1, true, true), (2, true, true), (3, true, true)]);
        assert_eq!(streak(&both, 3), (3, true));
        assert_eq!(streak(&both, 4), (3, false));
        assert_eq!(streak(&both, 5), (0, false));
        let broken = days(&[(1, true, true), (2, true, false), (3, true, true)]);
        assert_eq!(streak(&broken, 3), (1, true));
        assert_eq!(streak(&days(&[(3, true, false)]), 3), (0, false));
    }

    #[test]
    fn long_streaks_are_kept_whole_and_broken_ones_let_go() {
        let mut long: Days = (1..=400).map(|d| (d, (true, true))).collect();
        long.insert(-5, (true, true));
        long.insert(0, (true, false));
        prune(&mut long, 401);
        assert_eq!(streak(&long, 401), (400, false), "a year and more still counts");
        assert_eq!(long.keys().next(), Some(&0), "days before the break are gone");
        let mut today_only = days(&[(10, true, false)]);
        prune(&mut today_only, 10);
        assert!(today_only.contains_key(&10), "today, still to be finished, stays");
    }

    #[test]
    fn days_follow_the_offset_and_tiers_the_length() {
        assert_eq!(day_of(86_400_000, 0), 1);
        assert_eq!(day_of(86_400_000 - 1, 0), 0);
        assert_eq!(day_of(86_400_000 - 1, 60), 1);
        assert_eq!(day_of(86_400_000, -60), 0, "a clock west of UTC is still on the day before");
        assert_eq!(tier(6).0, "");
        assert_eq!(tier(7).0, "Bronze");
        assert_eq!(tier(100).0, "Elite");
    }
}
