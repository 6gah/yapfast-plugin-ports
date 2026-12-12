//! Follow Voice User: follow a friend in voice chat.
//!
//! A port of Equicord's FollowVoiceUser (GPL-3.0-or-later, TheArmagan,
//! https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/equicordplugins/followVoiceUser).
//! The original switches the account's call by itself the moment the followed
//! friend changes channel. Yapfast lets a plugin join a call only on a click
//! (`voice.join`), so the move is offered in a toast with a Join button; leaving
//! when they leave needs no click and happens by itself, as in the original.

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct FollowVoiceUser {
    host: Host,
    /// Bare ids of the account's friends, from `people.friends`.
    friends: Vec<String>,
    friends_known: bool,
    /// The friend being followed and the channel they were last seen in.
    followed: Option<Followed>,
    /// Friends' names as the friends list gave them, by bare id.
    names: Vec<(String, String)>,
    /// A follow asked for before the friends list arrived: the person.
    waiting: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
struct Followed {
    person: String,
    name: String,
    last_room: String,
}

fn bare(id: &str) -> &str {
    yapfast_pdk::discord::person_id(id)
}

impl FollowVoiceUser {
    fn ask_friends(&mut self) {
        if let Some(answer) = self.host.ask(method::PEOPLE_FRIENDS, json!({}), "friends") {
            self.reply("friends", answer);
        }
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        if tag != "friends" {
            return;
        }
        if let HostReturn::Ok(Value::Array(list)) = answer {
            self.friends = list.iter().filter_map(|f| f["id"].as_str()).map(|id| bare(id).to_owned()).collect();
            self.friends_known = true;
            self.names = list.iter().filter_map(|f| Some((bare(f["id"].as_str()?).to_owned(), f["name"].as_str()?.to_owned()))).collect();
            if let Some(person) = self.waiting.take() {
                self.toggle(&person);
            }
        }
    }

    /// Follow Equicord's menu check: choosing it again on the same person stops following.
    fn toggle(&mut self, person: &str) {
        let id = bare(person).to_owned();
        if self.followed.as_ref().is_some_and(|f| bare(&f.person) == id) {
            self.followed = None;
            ui::toast_icon("Stopped following", "users");
            return;
        }
        if !self.friends_known {
            self.waiting = Some(person.to_owned());
            self.ask_friends();
            return;
        }
        if !self.friends.contains(&id) {
            ui::toast_icon("Only a friend can be followed", "users");
            return;
        }
        let name = self.friend_name(&id);
        self.followed = Some(Followed { person: person.to_owned(), name: name.clone(), last_room: String::new() });
        ui::toast_icon(&format!("Following {name} in voice"), "users");
    }

    fn friend_name(&self, id: &str) -> String {
        self.names.iter().find(|(i, _)| i == id).map(|(_, n)| n.clone()).unwrap_or_else(|| "them".to_owned())
    }

    fn in_call(&self) -> bool {
        matches!(kit::Request::new(method::VOICE_STATE, json!({})).call(), HostReturn::Ok(v) if !v.is_null())
    }

    fn joined(&mut self, person: &str, name: &str, room: &str) {
        let Some(f) = &mut self.followed else { return };
        if bare(person) != bare(&f.person) || room == f.last_room {
            return;
        }
        f.last_room = room.to_owned();
        if !name.is_empty() {
            f.name = name.to_owned();
        }
        let who = f.name.clone();
        if self.host.boolean("only_when_in_voice") && !self.in_call() {
            return;
        }
        // The call asked to be joined is the room itself; the button is the person's click.
        let room_name = match kit::Request::new(method::ROOMS_GET, json!({ "room": room })).call() {
            HostReturn::Ok(v) => v["name"].as_str().unwrap_or("a call").to_owned(),
            _ => "a call".to_owned(),
        };
        ui::set_slot(
            "toast",
            ui::tree([ui::row([ui::list_row(
                "",
                &ui::clip(&format!("{who} moved to {room_name}"), 80),
                "Follow them there",
                false,
                [ui::small(ui::primary(&format!("join:{room}"), "Join"))],
            )])]),
        );
    }

    fn left(&mut self, person: &str) {
        let Some(f) = &mut self.followed else { return };
        if bare(person) != bare(&f.person) {
            return;
        }
        f.last_room.clear();
        if self.host.boolean("leave_when_user_leaves") {
            kit::Request::new(method::VOICE_LEAVE, json!({})).post();
        }
    }
}

impl Plugin for FollowVoiceUser {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        self.ask_friends();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        for (tag, answer) in self.host.absorb(ctx).replies {
            self.reply(&tag, answer);
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        let p = event.payload();
        let person = p["person"].as_str().unwrap_or_default().to_owned();
        match event.kind().to_string().as_str() {
            "voice_join" => {
                let (name, room) = (p["name"].as_str().unwrap_or_default().to_owned(), p["room"].as_str().unwrap_or_default().to_owned());
                self.joined(&person, &name, &room);
            }
            "voice_leave" => self.left(&person),
            _ => {}
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } if action == "fvu-follow-user" => self.toggle(&target),
            Input::Widget { slot, id, .. } if slot == "toast" => {
                if let Some(room) = id.strip_prefix("join:") {
                    ui::clear_slot("toast");
                    if let Some(f) = &mut self.followed {
                        f.last_room = room.to_owned();
                    }
                    if let Some(message) = kit::request::refusal(&kit::voice::join(room, false).call()) {
                        ui::toast_icon(&format!("Couldn't join: {message}"), "close");
                    }
                }
            }
            _ => {}
        }
    }
}

yapfast_plugin!(FollowVoiceUser);

#[cfg(test)]
mod tests {
    #[test]
    fn manifest_parses() {
        let manifest: yapfast_pdk::json::Value = yapfast_pdk::json::from_str(super::MANIFEST).expect("the manifest is JSON");
        assert!(manifest["settings"].is_array());
        assert_eq!(manifest["menus"][0]["action"], "fvu-follow-user");
    }

    #[test]
    fn ids_are_bare() {
        assert_eq!(super::bare("discord:42"), "42");
        assert_eq!(super::bare("42"), "42");
    }
}
