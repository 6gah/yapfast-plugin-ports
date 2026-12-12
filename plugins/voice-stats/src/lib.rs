//! Voice Stats: time spent in calls with each person.
//!
//! Re-implemented from the behaviour of Equicord's VoiceStats (GPL-3.0); no
//! code of it is used. `voice_state` carries the whole call each time it
//! changes, and a timer adds up the quiet minutes in between.

use std::collections::{BTreeMap, BTreeSet};

use kit::text::discord_id;
use kit::{Host, ui};
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Time {
    pub name: String,
    pub ms: u64,
    pub calls: u64,
}

#[derive(Default)]
struct Stats {
    host: Host,
    totals: BTreeMap<String, Time>,
    loaded: bool,
    /// Who was with you when the call last changed, and when.
    with: BTreeSet<String>,
    since: u64,
    in_call: bool,
    dirty: bool,
}

/// `3h 20m 5s`, `45m 0s`, `20s`, as the original writes a voice time.
pub fn spoken(ms: u64) -> String {
    let seconds = ms / 1000;
    let (h, m, s) = (seconds / 3600, seconds % 3600 / 60, seconds % 60);
    if h > 0 {
        format!("{h}h {m}m {s}s")
    } else if m > 0 {
        format!("{m}m {s}s")
    } else {
        format!("{s}s")
    }
}

impl Stats {
    fn load(&mut self) {
        if !self.loaded {
            self.totals = self.host.get("totals").unwrap_or_default();
            self.loaded = true;
        }
    }

    fn save(&mut self) {
        if self.dirty {
            self.host.put("totals", &self.totals);
            self.dirty = false;
        }
    }

    /// Adds the time since the last look to everyone who was with you.
    fn accrue(&mut self, now: u64) {
        if self.in_call && self.since > 0 && now > self.since {
            let spent = now - self.since;
            for id in self.with.clone() {
                if let Some(time) = self.totals.get_mut(&id) {
                    time.ms += spent;
                    self.dirty = true;
                }
            }
        }
        self.since = now;
    }

    fn voice(&mut self, now: u64, call: &Value) {
        self.load();
        self.accrue(now);
        let people: Vec<(String, String, bool)> = call["people"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|p| Some((p["id"].as_str()?.to_owned(), p["name"].as_str().unwrap_or_default().to_owned(), p["own"].as_bool().unwrap_or(false))))
            .collect();
        let was_in = self.in_call;
        self.in_call = call["room"].is_string() && call["phase"].as_str() != Some("joining");
        let mut with = BTreeSet::new();
        let count = people.len();
        if self.in_call && (self.host.boolean("alone") || count >= 3) {
            for (id, name, own) in &people {
                if *own {
                    continue;
                }
                let time = self.totals.entry(id.clone()).or_default();
                if !name.is_empty() {
                    time.name = name.clone();
                }
                if !self.with.contains(id) {
                    time.calls += 1;
                    self.dirty = true;
                }
                with.insert(id.clone());
            }
        }
        self.with = with;
        if self.in_call && !was_in {
            let _ = timers::every(60_000, "tick");
        } else if !self.in_call && was_in {
            let _ = timers::cancel("tick");
        }
        self.save();
    }

    /// The time spent in calls with them, when there is any.
    fn time(&self, id: &str) -> Option<&Time> {
        self.totals.get(id).filter(|time| time.ms > 0)
    }

    /// A profile opened: the time spent in calls with that person, in a line
    /// drawn for them alone; nothing when there is none yet.
    fn profile(&mut self, person: &str) {
        let id = discord_id(person).unwrap_or(person).to_owned();
        self.load();
        if self.host.boolean("profile")
            && let Some(time) = self.time(&id)
        {
            // Yapfast's own heading ("Voice Stats", the plugin's name) sits over it as "Member Since" does, so
            // the section is just the kit's microphone and the time, straight on the profile's ground.
            let tree = ui::tree([ui::row([ui::icon_text("mic", &spoken(time.ms))])]);
            ui::set_slot_for("profile.section", person, tree);
        } else {
            ui::clear_slot_for("profile.section", person);
        }
    }

    fn together(&mut self, person: &str) {
        self.load();
        let id = discord_id(person).unwrap_or(person);
        let mut rows = vec![ui::row([ui::title("Voice Time")])];
        match self.time(id) {
            Some(time) => {
                let with = if time.name.is_empty() { "them".to_owned() } else { time.name.replace('*', "\\*") };
                rows.push(ui::row([ui::text(&spoken(time.ms))]));
                rows.push(ui::row([ui::muted(&format!("In calls with {with}, over {} call{}", time.calls, if time.calls == 1 { "" } else { "s" }))]));
            }
            None => rows.push(ui::row([ui::empty_state("clock", "No voice time together yet", "It adds up while you're in a call with them.")])),
        }
        ui::dialog(ui::tree(rows));
    }
}

impl Plugin for Stats {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // No drawing for everyone: each profile that opens gets its own.
        ui::clear_slot("profile.section");
        Ok(())
    }

    fn deactivate(&mut self, _ctx: &Context<'_>) -> Result<Option<String>> {
        self.accrue(kit::now_ms());
        self.save();
        Ok(None)
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        self.host.absorb(ctx);
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag == "tick" {
            self.load();
            self.accrue(kit::now_ms());
            self.save();
        }
        Ok(())
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if event.kind().to_string() == "voice_state" {
            let (at, payload) = (event.at(), event.payload().clone());
            self.voice(at, &payload);
        } else if let Some(opened) = kit::ProfileOpen::of(&event) {
            self.profile(&opened.person);
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } if action == "together" => self.together(&target),
            _ => {}
        }
    }

    fn command(&mut self, _ctx: &Context<'_>, command: Command) -> Result<Reply> {
        self.load();
        if command.name == "voicestats-reset" {
            self.totals.clear();
            self.host.remove("totals");
            return Ok(Reply::notice("Forgot all voice time"));
        }
        let search = command.string("search").unwrap_or_default().trim().to_lowercase();
        let mut found: Vec<(&String, &Time)> =
            self.totals.iter().filter(|(id, t)| t.ms > 0 && (search.is_empty() || id.contains(&search) || t.name.to_lowercase().contains(&search))).collect();
        found.sort_by(|a, b| b.1.ms.cmp(&a.1.ms));
        if found.is_empty() {
            return Ok(Reply::notice("No voice time yet"));
        }
        let top = self.host.integer("top").clamp(3, 30) as usize;
        let lines: Vec<String> = found.iter().take(top).map(|(id, t)| format!("**{}** `{id}`: {} in {} calls", t.name.replace('*', "\\*"), spoken(t.ms), t.calls)).collect();
        Ok(Reply::notice(lines.join("\n")))
    }
}

yapfast_plugin!(Stats);

#[cfg(test)]
mod tests {
    use super::spoken;

    #[test]
    fn times() {
        assert_eq!(spoken(20_000), "20s");
        assert_eq!(spoken(45 * 60_000), "45m 0s");
        assert_eq!(spoken(200 * 60_000 + 5_000), "3h 20m 5s");
        assert_eq!(spoken(2 * 3_600_000), "2h 0m 0s");
    }
}
