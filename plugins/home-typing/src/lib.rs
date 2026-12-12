//! Home Typing: the home button shows that someone in a DM is typing.
//!
//! A port of Equicord's HomeTyping (GPL-3.0-or-later, Samwich): the original swaps the Home
//! button's logo for Discord's typing dots while anyone in a private channel types. Here the
//! `typing` event (DMs only, not the account's own) marks the home with `ui.mark_place`.
//! Discord sends no "stopped typing", so each typist is kept for the hold time and dropped
//! by a one-second timer that runs only while someone is typing, or when they send their message.

use kit::{Host, MemberBadge, PlaceMark, rail};
use yapfast_pdk::json::Value;
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const SWEEP: &str = "sweep";
/// A direct message or group DM's room id.
const DM_PREFIX: &str = "discord:@me:";

#[derive(Clone, Debug, PartialEq)]
struct Typist {
    room: String,
    person: String,
    name: String,
    /// Seconds left before Yapfast stops counting this person.
    left: u32,
}

#[derive(Default)]
struct HomeTyping {
    host: Host,
    typing: Vec<Typist>,
    /// What the home mark last said, so an unchanged state sends nothing.
    shown: Option<PlaceMark>,
}

/// "Ada is typing", "Ada and Bo are typing", "Ada, Bo and 2 others are typing".
fn sentence(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => format!("{one} is typing"),
        [a, b] => format!("{a} and {b} are typing"),
        [a, b, rest @ ..] => format!("{a}, {b} and {} other{} are typing", rest.len(), if rest.len() == 1 { "" } else { "s" }),
    }
}

impl HomeTyping {
    fn hold(&self) -> u32 {
        self.host.integer("hold_seconds").clamp(3, 30) as u32
    }

    fn ignored(&self, person: &str) -> bool {
        match self.host.setting("ignored_people") {
            Some(Value::Array(list)) => list.iter().filter_map(Value::as_str).any(|one| one == person),
            Some(Value::String(one)) => one == person,
            _ => false,
        }
    }

    /// Names, each person once, in the order they began.
    fn people(&self) -> Vec<&Typist> {
        let mut seen: Vec<&Typist> = Vec::new();
        for typist in &self.typing {
            if !seen.iter().any(|one| one.person == typist.person) {
                seen.push(typist);
            }
        }
        seen
    }

    fn draw(&mut self) {
        let people = self.people();
        let mark = if people.is_empty() {
            None
        } else {
            let mut mark = PlaceMark::home();
            let icon = self.host.string("icon");
            if icon != "logo" {
                mark = mark.icon(&icon);
            }
            if self.host.boolean("badge") {
                mark = mark.badge(MemberBadge::new(&people.len().to_string(), "accent"));
            }
            if self.host.boolean("tooltip") {
                let names: Vec<&str> = people.iter().map(|one| one.name.as_str()).collect();
                mark = mark.tooltip(&sentence(&names));
            }
            if mark.is_empty() {
                // Nothing to draw with these settings: say it with the unread dot.
                mark = mark.unread(true);
            }
            Some(mark)
        };
        if mark.as_ref().map(PlaceMark::request).map(|r| r.payload.clone())
            == self.shown.as_ref().map(PlaceMark::request).map(|r| r.payload.clone())
        {
            return;
        }
        match &mark {
            Some(mark) => {
                mark.send();
            }
            None => {
                rail::clear(rail::Spot::Home, "").done();
            }
        }
        self.shown = mark;
    }

    fn typed(&mut self, room: &str, person: &str, name: &str) {
        if !room.starts_with(DM_PREFIX) || person.is_empty() || self.ignored(person) {
            return;
        }
        let left = self.hold();
        match self.typing.iter_mut().find(|one| one.room == room && one.person == person) {
            Some(one) => {
                one.left = left;
                if !name.is_empty() {
                    one.name = name.to_owned();
                }
            }
            None => self.typing.push(Typist {
                room: room.to_owned(),
                person: person.to_owned(),
                name: if name.is_empty() { "Someone".into() } else { name.to_owned() },
                left,
            }),
        }
        let _ = timers::after(1000, SWEEP);
        self.draw();
    }

    fn sent(&mut self, room: &str, person: &str) {
        let before = self.typing.len();
        self.typing.retain(|one| !(one.room == room && one.person == person));
        if self.typing.len() != before {
            self.draw();
        }
    }
}

impl Plugin for HomeTyping {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        if self.host.absorb(ctx).touched() {
            self.shown = None;
            self.draw();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        let room = event.room().unwrap_or_default().to_owned();
        let author = event.author().unwrap_or_default().to_owned();
        if event.is_own() {
            return Ok(());
        }
        match event.kind().as_str() {
            "typing" => {
                let payload = event.payload();
                // `person` when the batch names who; otherwise the event's author.
                let person = payload["person"].as_str().map(str::to_owned).unwrap_or(author);
                let name = payload["name"].as_str().unwrap_or_default().to_owned();
                self.typed(&room, &person, &name);
            }
            "message_create" => self.sent(&room, &author),
            _ => {}
        }
        Ok(())
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag != SWEEP {
            return Ok(());
        }
        for one in &mut self.typing {
            one.left = one.left.saturating_sub(1);
        }
        self.typing.retain(|one| one.left > 0);
        self.draw();
        if !self.typing.is_empty() {
            let _ = timers::after(1000, SWEEP);
        }
        Ok(())
    }
}

yapfast_plugin!(HomeTyping);

#[cfg(test)]
mod tests {
    use super::sentence;

    #[test]
    fn manifest_parses() {
        let manifest: yapfast_pdk::json::Value = yapfast_pdk::json::from_str(super::MANIFEST).expect("the manifest is JSON");
        assert!(manifest["settings"].is_array());
    }

    #[test]
    fn who_is_typing_reads_as_a_sentence() {
        assert_eq!(sentence(&["Ada"]), "Ada is typing");
        assert_eq!(sentence(&["Ada", "Bo"]), "Ada and Bo are typing");
        assert_eq!(sentence(&["Ada", "Bo", "Cy"]), "Ada, Bo and 1 other are typing");
        assert_eq!(sentence(&["Ada", "Bo", "Cy", "Di"]), "Ada, Bo and 2 others are typing");
    }
}
