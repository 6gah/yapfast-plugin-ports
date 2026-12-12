//! ReactionTimestamps: when each reaction was added.
//!
//! A port of Equicord's ReactionTimestamps (GPL-3.0-or-later, Kurt). The original writes
//! "<username> at <time>" under each name in Discord's reaction popout, from the reaction events it
//! saw while it ran. Yapfast's reaction list is its own window, so the times come in a dialog from
//! the message's menu ("Reaction times"): each person's reaction with its time. Times are kept for
//! reactions added while the plugin ran (Discord never says when an older one was added), the
//! oldest forgotten first.

use std::collections::HashMap;

use kit::message::Reaction;
use kit::{Host, ui};
use serde::{Deserialize, Serialize};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stamp {
    pub message: String,
    pub key: String,
    pub person: String,
    pub at: u64,
}

#[derive(Default)]
struct ReactionTimestamps {
    host: Host,
    stamps: Vec<Stamp>,
    /// person -> (name, username)
    names: HashMap<String, (String, String)>,
    asked: Vec<String>,
    offset: i64,
    /// The system language is US English (month first, 12 hours), as the browser's `Intl` would write it.
    us: bool,
    /// The message whose dialog is open.
    open: Option<String>,
}

fn bare(id: &str) -> &str {
    id.rsplit(':').next().unwrap_or(id)
}

/// `at` (ms since 1970) as local words, as `Intl.DateTimeFormat` with medium styles writes them: "Nov 29, 2026, 1:02:03 AM"
/// (US English) or "29 Nov 2026, 01:02:03" (the rest), with or without the date and seconds, 24 or 12 hours.
pub fn stamp(at: u64, offset_minutes: i64, date: bool, seconds: bool, twelve: bool, month_first: bool) -> String {
    let total = (at / 1000) as i64 + offset_minutes * 60;
    let (days, day) = (total.div_euclid(86_400), total.rem_euclid(86_400));
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    let name = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][(month - 1) as usize];
    let (h, m, s) = (day / 3600, day % 3600 / 60, day % 60);
    let clock = if twelve {
        let hour = if h % 12 == 0 { 12 } else { h % 12 };
        let ampm = if h < 12 { "AM" } else { "PM" };
        if seconds { format!("{hour}:{m:02}:{s:02} {ampm}") } else { format!("{hour}:{m:02} {ampm}") }
    } else if seconds {
        format!("{h:02}:{m:02}:{s:02}")
    } else {
        format!("{h:02}:{m:02}")
    };
    if !date {
        clock
    } else if month_first {
        format!("{name} {d}, {year}, {clock}")
    } else {
        format!("{d} {name} {year}, {clock}")
    }
}

impl ReactionTimestamps {
    fn keep(&self) -> usize {
        self.host.integer("keep").clamp(100, 20_000) as usize
    }

    fn remember(&mut self, reaction: &Reaction, add: bool) {
        let same = |s: &Stamp| bare(&s.message) == bare(&reaction.message) && s.key == reaction.key && bare(&s.person) == bare(&reaction.person);
        self.stamps.retain(|s| !same(s));
        if add {
            self.stamps.push(Stamp { message: reaction.message.clone(), key: reaction.key.clone(), person: reaction.person.clone(), at: kit::now_ms() });
            let keep = self.keep();
            if self.stamps.len() > keep {
                let over = self.stamps.len() - keep;
                self.stamps.drain(..over);
            }
        }
        if self.host.boolean("remember_across_restarts") {
            let stamps = self.stamps.clone();
            self.host.put("stamps", &stamps);
        }
    }

    fn lookup(&mut self, person: &str) {
        if self.names.contains_key(person) || self.asked.iter().any(|one| one == person) {
            return;
        }
        self.asked.push(person.to_owned());
        if let Some(answer) = self.host.ask("people.get", json!({ "person": person }), &format!("who|{person}")) {
            self.named(person, &answer);
        }
    }

    fn named(&mut self, person: &str, answer: &HostReturn) {
        if let HostReturn::Ok(value) = answer {
            let text = |key: &str| value[key].as_str().unwrap_or_default().to_owned();
            let name = if !text("display_name").is_empty() { text("display_name") } else { text("name") };
            self.names.insert(person.to_owned(), (name, text("username")));
        }
    }

    fn dialog(&mut self, message: &str) {
        self.open = Some(message.to_owned());
        let mine: Vec<Stamp> = self.stamps.iter().filter(|s| bare(&s.message) == bare(message)).cloned().collect();
        for one in &mine {
            self.lookup(&one.person);
        }
        let (date, seconds) = (self.host.boolean("show_date"), self.host.boolean("show_seconds"));
        let twelve = match self.host.string("clock").as_str() {
            "12" => true,
            "24" => false,
            _ => self.us,
        };
        let month_first = match self.host.string("date_order").as_str() {
            "mdy" => true,
            "dmy" => false,
            _ => self.us,
        };
        let mut rows = vec![ui::row([ui::title("Reaction times")])];
        if mine.is_empty() {
            rows.push(ui::row([ui::empty_state("clock", "No times for this message", "Only reactions added while Yapfast was open have a time; Discord does not say when an older one was added.")]));
        }
        let mut keys: Vec<&str> = Vec::new();
        for one in &mine {
            if !keys.contains(&one.key.as_str()) {
                keys.push(&one.key);
            }
        }
        for key in keys {
            rows.push(ui::row([ui::caption(key)]));
            for one in mine.iter().filter(|s| s.key == key) {
                let (name, username) = self.names.get(&one.person).cloned().unwrap_or_default();
                let name = if name.is_empty() { "Someone".to_owned() } else { name };
                let who = if username.is_empty() { String::new() } else { format!("{username} at ") };
                let sub = format!("{who}{}", stamp(one.at, self.offset, date, seconds, twelve, month_first));
                rows.push(ui::row([ui::list_row("", &name, &sub, true, [])]));
            }
        }
        rows.push(ui::dialog_buttons(None, ("close", "Close"), "primary"));
        ui::dialog(ui::tree(rows));
    }
}

impl Plugin for ReactionTimestamps {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        if self.host.boolean("remember_across_restarts") {
            self.stamps = self.host.get("stamps").unwrap_or_default();
        }
        if let Some(HostReturn::Ok(value)) = self.host.ask("app.locale", json!({}), "locale") {
            self.offset = value["utc_offset_minutes"].as_i64().unwrap_or(0);
            self.us = value["locale"].as_str().is_some_and(|l| l.eq_ignore_ascii_case("en-us"));
        }
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let mut named = false;
        for (tag, answer) in &answers.replies {
            if tag == "locale" {
                if let HostReturn::Ok(value) = answer {
                    self.offset = value["utc_offset_minutes"].as_i64().unwrap_or(0);
                    self.us = value["locale"].as_str().is_some_and(|l| l.eq_ignore_ascii_case("en-us"));
                }
            } else if let Some(person) = tag.strip_prefix("who|") {
                self.named(person, answer);
                named = true;
            }
        }
        // Only a name arriving redraws the dialog: its own opening is answered too.
        if named && let Some(open) = self.open.clone() {
            self.dialog(&open);
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        let add = match event.kind().as_str() {
            "reaction_add" => true,
            "reaction_remove" => false,
            _ => return Ok(()),
        };
        if let Some(reaction) = Reaction::read(&event.payload()) {
            self.remember(&reaction, add);
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } if action == "times" => self.dialog(&target),
            Input::Widget { slot, id, .. } if slot == "dialog" && id == "close" => {
                self.open = None;
                ui::clear_slot("dialog");
            }
            _ => {}
        }
    }
}

yapfast_plugin!(ReactionTimestamps);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_parses() {
        let manifest: Value = yapfast_pdk::json::from_str(MANIFEST).expect("the manifest is JSON");
        assert_eq!(manifest["settings"].as_array().unwrap().len(), 6);
    }

    #[test]
    fn times_read_in_every_style() {
        // 2026-11-29 01:02:03 UTC
        let at = 1_795_914_123_000;
        assert_eq!(stamp(at, 0, true, true, false, false), "29 Nov 2026, 01:02:03");
        assert_eq!(stamp(at, 0, true, true, true, true), "Nov 29, 2026, 1:02:03 AM");
        assert_eq!(stamp(at, 60, false, false, false, false), "02:02");
        assert_eq!(stamp(at, 0, false, true, true, false), "1:02:03 AM");
        assert_eq!(stamp(at + 12 * 3_600_000, 0, false, false, true, false), "1:02 PM");
        assert_eq!(stamp(at - 3_600_000, 0, false, false, true, false), "12:02 AM");
    }
}
