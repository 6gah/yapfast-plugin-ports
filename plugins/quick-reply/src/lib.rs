//! Quick Reply: keybinds that step a reply, or an edit of your own message,
//! back and forth through the open conversation's messages.
//!
//! Re-implemented from the behaviour of Vencord's and Equicord's QuickReply
//! (GPL-3.0); no code of it is used. The plugin keeps the messages it has
//! seen in the open room (`messages.history` on opening it, then the message
//! events), so a keybind, which is a person's gesture, answers at once with
//! `discord.start_reply` / `discord.start_edit`.

use std::collections::HashSet;

use kit::Host;
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::event::MessageView;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const SECTIONS: &[(&str, &[&str])] = &[("Which messages", &["ignore_blocked", "ignore_bots", "reply_own"]), ("Stepping", &["at_end", "jump"])];
const INTRO: &str = "Bind the four keys in Settings > Keybinds (Vencord uses Ctrl+Up / Ctrl+Down to reply and Ctrl+Shift+Up / Down to edit). A bound key works wherever Yapfast hears it, not only in the composer.";
/// Messages kept for the open room, the newest.
const KEPT: usize = 300;

#[derive(Default)]
struct QuickReply {
    host: Host,
    room: String,
    /// The open room's messages, oldest first.
    messages: Vec<MessageView>,
    blocked: HashSet<String>,
    /// Where the last reply / edit step stopped.
    reply: Option<String>,
    edit: Option<String>,
}

/// The id a step lands on among `ids` (oldest first). `None` means stay.
/// With no cursor, or one that is gone, a step starts at the newest, as the
/// original does in either direction.
pub fn step(ids: &[String], cursor: Option<&str>, up: bool, wrap: bool) -> Option<String> {
    let last = ids.len().checked_sub(1)?;
    let Some(at) = cursor.and_then(|id| ids.iter().position(|one| one == id)) else {
        return Some(ids[last].clone());
    };
    let to = if up {
        match at.checked_sub(1) {
            Some(to) => to,
            None if wrap => last,
            None => return None,
        }
    } else if at < last {
        at + 1
    } else if wrap {
        0
    } else {
        return None;
    };
    (to != at).then(|| ids[to].clone())
}

impl QuickReply {
    fn remember(&mut self, message: MessageView) {
        if !message.room.is_empty() && message.room != self.room {
            return;
        }
        match self.messages.iter().position(|one| one.id == message.id) {
            Some(at) => self.messages[at] = message,
            None => {
                self.messages.push(message);
                self.messages.sort_by_key(|one| one.at);
                if self.messages.len() > KEPT {
                    self.messages.remove(0);
                }
            }
        }
    }

    /// The messages a step may land on, as ids, oldest first.
    fn candidates(&self, replying: bool) -> Vec<String> {
        self.messages
            .iter()
            .filter(|m| !m.deleted)
            .filter(|m| if replying { self.host.boolean("reply_own") || !m.author.own } else { m.author.own })
            .filter(|m| m.author.own || !(self.host.boolean("ignore_blocked") && self.blocked.contains(kit::text::person_id(&m.author.id))))
            .filter(|m| m.author.own || !(self.host.boolean("ignore_bots") && m.author.bot))
            .map(|m| m.id.clone())
            .collect()
    }

    fn walk(&mut self, replying: bool, up: bool) {
        if self.room.is_empty() {
            return;
        }
        let ids = self.candidates(replying);
        let cursor = if replying { self.reply.clone() } else { self.edit.clone() };
        let Some(to) = step(&ids, cursor.as_deref(), up, self.host.string("at_end") == "wrap") else { return };
        let call = if replying { method::DISCORD_START_REPLY } else { method::DISCORD_START_EDIT };
        kit::post(call, json!({ "room": self.room, "message": to }));
        if self.host.boolean("jump") {
            kit::post(method::MESSAGES_JUMP_TO, json!({ "room": self.room, "message": to }));
        }
        if replying { self.reply = Some(to) } else { self.edit = Some(to) }
    }

    fn ask(&mut self, method: &str, payload: impl serde::Serialize, tag: &str) {
        if let Some(answer) = self.host.ask(method, payload, tag) {
            self.answer(tag.to_owned(), answer);
        }
    }

    fn answer(&mut self, tag: String, answer: HostReturn) {
        match (tag.split_once(':'), answer) {
            (Some(("history", room)), HostReturn::Ok(Value::Array(list))) if room == self.room => {
                for one in list {
                    if let Ok(message) = yapfast_pdk::json::from_value::<MessageView>(one) {
                        self.remember(message);
                    }
                }
            }
            (None, HostReturn::Ok(Value::Array(list))) if tag == "blocked" => {
                self.blocked = list.iter().filter_map(|one| one["id"].as_str().map(str::to_owned)).collect();
            }
            // A failed lookup is quiet: stepping works from what was seen.
            _ => {}
        }
    }
}

impl Plugin for QuickReply {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        kit::form::show(Some(INTRO), SECTIONS);
        if self.host.boolean("ignore_blocked") {
            self.ask(method::PEOPLE_BLOCKED, json!({}), "blocked");
        }
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        for (tag, answer) in self.host.absorb(ctx).replies {
            self.answer(tag, answer);
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        match &event {
            Event::RoomSelected(_) => {
                self.room = event.room().unwrap_or_default().to_owned();
                self.messages.clear();
                self.reply = None;
                self.edit = None;
                let room = self.room.clone();
                self.ask(method::MESSAGES_HISTORY, json!({ "room": room, "limit": 100 }), &format!("history:{room}"));
                if self.host.boolean("ignore_blocked") {
                    self.ask(method::PEOPLE_BLOCKED, json!({}), "blocked");
                }
            }
            Event::MessageCreate(_) => {
                if let Some(message) = event.message() {
                    // Sending ends a reply or an edit.
                    if message.author.own && message.room == self.room {
                        self.reply = None;
                        self.edit = None;
                    }
                    self.remember(message);
                }
            }
            Event::MessageUpdate(_) => {
                if let Some(message) = event.message() {
                    if message.author.own && self.edit.as_deref() == Some(message.id.as_str()) {
                        self.edit = None;
                    }
                    self.remember(message);
                }
            }
            Event::MessageDelete(_) => {
                let id = event.payload()["id"].as_str().unwrap_or_default().to_owned();
                self.messages.retain(|one| one.id != id);
            }
            _ => {}
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        if let Input::Keybind { action } = input {
            match action.as_str() {
                "reply_up" => self.walk(true, true),
                "reply_down" => self.walk(true, false),
                "edit_up" => self.walk(false, true),
                "edit_down" => self.walk(false, false),
                _ => {}
            }
        }
    }
}

yapfast_plugin!(QuickReply);

#[cfg(test)]
mod tests {
    use super::*;

    fn ids() -> Vec<String> {
        ["a", "b", "c"].map(String::from).to_vec()
    }

    #[test]
    fn steps_from_the_newest() {
        assert_eq!(step(&ids(), None, true, false).as_deref(), Some("c"));
        assert_eq!(step(&ids(), None, false, false).as_deref(), Some("c"));
        assert_eq!(step(&ids(), Some("gone"), true, false).as_deref(), Some("c"));
        assert_eq!(step(&ids(), Some("c"), true, false).as_deref(), Some("b"));
        assert_eq!(step(&ids(), Some("a"), false, false).as_deref(), Some("b"));
        assert_eq!(step(&[], None, true, true), None);
    }

    #[test]
    fn the_ends_stay_or_wrap() {
        assert_eq!(step(&ids(), Some("a"), true, false), None);
        assert_eq!(step(&ids(), Some("c"), false, false), None);
        assert_eq!(step(&ids(), Some("a"), true, true).as_deref(), Some("c"));
        assert_eq!(step(&ids(), Some("c"), false, true).as_deref(), Some("a"));
        assert_eq!(step(&["x".to_owned()], Some("x"), true, true), None);
    }

    #[test]
    fn every_setting_has_a_section() {
        assert!(kit::form::missing(MANIFEST, SECTIONS).is_empty());
    }
}
