//! SidebarChat: a channel, thread or DM beside the conversation you are in.
//!
//! A port of Equicord's SidebarChat (GPL-3.0-or-later, Joona, justjxke). The original adds an Open
//! Sidebar Chat row to channel, thread, group DM and person menus, a second chat pane on the
//! right that it keeps across restarts, an Open Previous Chat action, and popout windows. The
//! pane is Yapfast's own room-beside panel (`ui.open_beside`); the popout windows cannot be made
//! here. The menu rows, the kept pane and Open Previous Chat are the port.

use kit::beside::BesideChange;
use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// Storage keys: the room kept beside across restarts, and the rooms Open Previous Chat steps through.
const KEPT: &str = "kept";
const HISTORY: &str = "history";

#[derive(Default)]
struct SidebarChat {
    host: Host,
    /// The conversation that is open.
    open: String,
    /// What shows beside it now, when a plugin put it there.
    beside: Option<String>,
    /// Rooms that were beside, oldest first, the one beside now last.
    history: Vec<String>,
    me: String,
    restored: bool,
}

/// The room to step back to: the newest of `history` that is neither what shows beside nor the
/// open conversation (which cannot sit beside itself).
pub fn previous<'a>(history: &'a [String], beside: Option<&str>, open: &str) -> Option<&'a str> {
    history.iter().rev().map(String::as_str).find(|room| Some(*room) != beside && *room != open)
}

/// `history` with `room` as its newest, kept to `most`.
pub fn remember(history: &mut Vec<String>, room: &str, most: usize) {
    history.retain(|one| one != room);
    history.push(room.to_owned());
    let extra = history.len().saturating_sub(most.max(2));
    history.drain(..extra);
}

/// Whether a Discord room can sit beside a conversation at all.
pub fn sits_beside(room: &str) -> bool {
    room.starts_with("discord:")
}

/// The direct message that is with a person known by `names`: a one-to-one DM whose name is one of them.
pub fn dm_of(rooms: &Value, names: &[String]) -> Option<String> {
    let wanted: Vec<String> = names.iter().map(|name| name.trim().to_lowercase()).filter(|name| !name.is_empty()).collect();
    rooms.as_array()?.iter().find_map(|room| {
        let direct = room["dm"].as_bool().unwrap_or(false) && !room["group"].as_bool().unwrap_or(false);
        let name = room["name"].as_str()?.trim().to_lowercase();
        (direct && wanted.contains(&name)).then(|| room["id"].as_str().map(str::to_owned)).flatten()
    })
}

impl SidebarChat {
    fn most(&self) -> usize {
        self.host.integer("history_size").clamp(2, 30) as usize
    }

    fn say(&self, words: &str) {
        if self.host.boolean("say_refusals") {
            ui::toast(words);
        }
    }

    fn show(&mut self, room: &str) {
        if room.is_empty() {
            return;
        }
        if !sits_beside(room) || room == self.open || !kit::beside::open(room).done() {
            self.say("That conversation can't open in the sidebar");
        }
    }

    /// Opens your direct message with a person: found by the person's names among the DM rows.
    fn show_person(&mut self, person: &str) {
        if person == self.me {
            return;
        }
        let mut names = Vec::new();
        if let Some(HostReturn::Ok(one)) = self.host.ask(method::PEOPLE_GET, json!({ "person": person }), "person") {
            for key in ["display_name", "name", "username"] {
                if let Some(name) = one[key].as_str() {
                    names.push(name.to_owned());
                }
            }
        }
        let rooms = match self.host.ask(method::ROOMS_LIST, json!({}), "rooms") {
            Some(HostReturn::Ok(list)) => list,
            _ => Value::Null,
        };
        match dm_of(&rooms, &names) {
            Some(room) => self.show(&room),
            None => self.say("No direct message with that person is in your list"),
        }
    }

    fn step_back(&mut self) {
        match previous(&self.history, self.beside.as_deref(), &self.open).map(str::to_owned) {
            Some(room) => self.show(&room),
            None => self.say("No earlier sidebar chat to open"),
        }
    }

    fn kept(&self) -> Option<String> {
        self.host.get::<String>(KEPT).filter(|room| !room.is_empty())
    }

    /// The kept room opens once after start, when a conversation is open.
    fn restore(&mut self) {
        if self.restored || self.open.is_empty() {
            return;
        }
        self.restored = true;
        if !self.host.boolean("persist_sidebar") {
            self.host.remove(KEPT);
            return;
        }
        if let Some(room) = self.kept().filter(|room| *room != self.open)
            && !kit::beside::open(&room).done()
        {
            self.host.remove(KEPT);
        }
    }

    fn beside_changed(&mut self, change: BesideChange) {
        self.beside = change.room.clone().filter(|_| change.split);
        match self.beside.clone() {
            Some(room) => {
                let most = self.most();
                remember(&mut self.history, &room, most);
                self.host.put(HISTORY, &self.history);
                if self.host.boolean("persist_sidebar") {
                    self.host.put(KEPT, &room);
                }
            }
            None if self.restored => self.host.remove(KEPT),
            None => {}
        }
    }
}

impl Plugin for SidebarChat {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        self.history = self.host.get::<Vec<String>>(HISTORY).unwrap_or_default();
        if let Some(HostReturn::Ok(me)) = self.host.ask(method::ACCOUNT_ME, json!({}), "me") {
            self.me = me["id"].as_str().unwrap_or_default().to_owned();
        }
        if let Some(HostReturn::Ok(room)) = self.host.ask(method::ROOMS_SELECTED, json!({}), "selected") {
            self.open = room["id"].as_str().unwrap_or_default().to_owned();
        }
        self.restore();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        for (tag, reply) in &answers.replies {
            if tag == "selected"
                && let HostReturn::Ok(room) = reply
            {
                self.open = room["id"].as_str().unwrap_or_default().to_owned();
                self.restore();
            }
        }
        if answers.touched() && !self.host.boolean("persist_sidebar") {
            self.host.remove(KEPT);
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        match &event {
            Event::RoomSelected(_) => {
                self.open = event.room().unwrap_or_default().to_owned();
                self.restore();
            }
            Event::Other(_) if matches!(event.kind(), EventKind::Other(name) if name == "beside_change") => {
                if let Some(change) = BesideChange::read(event.payload()) {
                    self.beside_changed(change);
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } if action == "open" => self.show(&target),
            Input::Menu { action, target } if action == "user" => {
                let person = kit::text::discord_id(&target).unwrap_or(&target).to_owned();
                self.show_person(&person);
            }
            Input::Keybind { action } if action == "previous" => self.step_back(),
            Input::Keybind { action } if action == "close" => {
                kit::beside::close().call();
            }
            _ => {}
        }
    }
}

yapfast_plugin!(SidebarChat);

#[cfg(test)]
mod tests {
    use super::*;

    fn rooms(list: &[&str]) -> Vec<String> {
        list.iter().map(|room| (*room).to_owned()).collect()
    }

    #[test]
    fn manifest_parses() {
        let manifest: Value = yapfast_pdk::json::from_str(MANIFEST).expect("the manifest is JSON");
        assert_eq!(manifest["menus"].as_array().unwrap().len(), 4);
    }

    #[test]
    fn previous_skips_what_shows_and_what_is_open() {
        let history = rooms(&["discord:1:1", "discord:1:2", "discord:1:3"]);
        assert_eq!(previous(&history, Some("discord:1:3"), "discord:1:9"), Some("discord:1:2"));
        assert_eq!(previous(&history, Some("discord:1:3"), "discord:1:2"), Some("discord:1:1"));
        assert_eq!(previous(&history, None, "discord:1:9"), Some("discord:1:3"));
        assert_eq!(previous(&rooms(&["discord:1:3"]), Some("discord:1:3"), "x"), None);
    }

    #[test]
    fn history_keeps_the_newest_without_repeats() {
        let mut history = rooms(&["a", "b", "c"]);
        remember(&mut history, "a", 3);
        assert_eq!(history, ["b", "c", "a"]);
        remember(&mut history, "d", 3);
        assert_eq!(history, ["c", "a", "d"]);
    }

    #[test]
    fn a_dm_is_found_by_the_persons_names() {
        let list = json!([
            { "id": "discord:@me:1", "name": "Group", "dm": true, "group": true },
            { "id": "discord:@me:2", "name": "Ada", "dm": true },
            { "id": "discord:1:3", "name": "ada", "dm": false },
        ]);
        assert_eq!(dm_of(&list, &["ada_l".to_owned(), "ADA".to_owned()]).as_deref(), Some("discord:@me:2"));
        assert_eq!(dm_of(&list, &["Group".to_owned()]), None, "a group chat is not a person's DM");
        assert_eq!(dm_of(&list, &[]), None);
    }
}
