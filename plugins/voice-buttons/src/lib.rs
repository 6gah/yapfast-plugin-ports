//! Voice Buttons: the people in your call, each with a Message button.
//!
//! Re-implemented from the behaviour of Equicord's VoiceButtons (GPL-3.0); no
//! code of it is used. The original puts DM, mute and deafen buttons on every
//! row of the voice user list. Yapfast has no slot on those rows and no call
//! that mutes or deafens someone else (or yourself), so this lists the call's
//! people over the account (`account.panel`) and in a dialog the voice
//! panel's People button opens, each row with a Message button. Who is muted,
//! deafened, live or on camera isn't repeated: Yapfast marks that itself on
//! the call's tiles and the sidebar's list of the call. A plugin can't create a DM, only open one the DM list holds, so
//! Message finds the DM whose name is that person's and opens it with
//! `discord.open_room`, which the click stands behind.

use std::collections::HashMap;

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// One person in the call.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Person {
    pub id: String,
    pub name: String,
    pub own: bool,
}

pub fn people(call: &Value) -> Vec<Person> {
    call["people"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|person| {
            Some(Person {
                id: person["id"].as_str()?.to_owned(),
                name: person["name"].as_str().unwrap_or_default().to_owned(),
                own: person["own"].as_bool().unwrap_or(false),
            })
        })
        .collect()
}

/// A friend's name and username, as `people.friends` gives them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Known {
    pub name: String,
    pub username: Option<String>,
    /// Their avatar's CDN address, when Discord gave one.
    pub avatar: String,
}

/// How a person is named: `both`, `global` or `username`.
pub fn shown_name(person: &Person, known: Option<&Known>, style: &str) -> String {
    let name = if person.name.trim().is_empty() {
        known.map(|known| known.name.clone()).unwrap_or_else(|| "Someone".to_owned())
    } else {
        person.name.trim().to_owned()
    };
    let username = known.and_then(|known| known.username.clone()).filter(|u| !u.is_empty()).map(|u| format!("@{u}"));
    match (style, username) {
        ("username", Some(username)) => username,
        ("both", Some(username)) if !username[1..].eq_ignore_ascii_case(&name) => format!("{name} / {username}"),
        _ => name,
    }
}

/// The DM in the sidebar's list that is with this person: a DM named exactly
/// as they are, by any of their names, the newest first as the list is. A room
/// names no recipient, so the name is all there is to go on; a group's name
/// lists several people and never equals one of them.
pub fn dm_for(rooms: &[Value], names: &[String]) -> Option<String> {
    let wanted: Vec<String> = names.iter().map(|n| n.trim().to_lowercase()).filter(|n| !n.is_empty()).collect();
    if wanted.is_empty() {
        return None;
    }
    rooms
        .iter()
        .filter(|room| room["dm"] == true)
        .find(|room| room["name"].as_str().is_some_and(|name| wanted.contains(&name.trim().to_lowercase())))
        .and_then(|room| room["id"].as_str().map(str::to_owned))
}

#[derive(Default)]
struct Buttons {
    host: Host,
    call: Vec<Person>,
    room: Option<String>,
    friends: HashMap<String, Known>,
    dialog: bool,
    /// Who a Message click is for, while the sidebar's list is read.
    wanted: Option<String>,
}

impl Buttons {
    fn style(&self) -> String {
        self.host.string("names")
    }

    fn visible(&self) -> Vec<&Person> {
        let hide_self = self.host.string("self") == "hide";
        self.call.iter().filter(|person| !(hide_self && person.own)).collect()
    }

    /// One person's row, as the original's buttons sit on a voice user's
    /// row: their avatar and name, and a small chat button whose tooltip names them as the names setting says.
    fn row(&self, person: &Person, index: usize) -> Value {
        let known = self.friends.get(&person.id);
        let name = shown_name(person, known, &self.style());
        let shown = shown_name(person, known, "global");
        let avatar = known.map(|known| known.avatar.as_str()).unwrap_or_default();
        let mut actions = Vec::new();
        if !person.own && self.host.boolean("show_chat_button") {
            let mut chat = ui::icon_button(&format!("dm.{index}"), "message", &format!("Open DMs with {name}"));
            chat["variant"] = json!("secondary");
            actions.push(ui::small(chat));
        }
        // Sized, so a person with no picture still gets their initial in the avatar's place.
        let mut item = ui::list_row(avatar, &shown, "", true, actions);
        // The sidebar's own people-in-a-call size: the compact row with a small avatar.
        item["width"] = json!(20);
        item["small"] = json!(true);
        ui::row([item])
    }

    fn draw(&self) {
        let in_call = self.room.is_some();
        let shown = self.visible();
        if in_call && self.host.boolean("list") && !shown.is_empty() {
            let most = self.host.integer("most").clamp(1, 14) as usize;
            let mut rows: Vec<Value> = shown.iter().take(most).map(|person| {
                let index = self.call.iter().position(|p| p.id == person.id).unwrap_or(0);
                self.row(person, index)
            }).collect();
            if shown.len() > most {
                rows.push(ui::row([ui::small(ui::link_button("more", &format!("{} more…", shown.len() - most)))]));
            }
            ui::set_slot("account.panel", ui::tree(rows));
        } else {
            ui::clear_slot("account.panel");
        }
        let button = ui::tree([ui::row([ui::icon_button("people", "users", "People in this call")])]);
        match self.host.string("button").as_str() {
            "panel" => {
                ui::set_slot("voice.panel", button);
                ui::clear_slot("call.actions");
            }
            "call" => {
                ui::set_slot("call.actions", button);
                ui::clear_slot("voice.panel");
            }
            _ => {
                ui::clear_slot("voice.panel");
                ui::clear_slot("call.actions");
            }
        }
        if self.dialog {
            self.draw_dialog();
        }
    }

    fn draw_dialog(&self) {
        let mut rows = vec![ui::row([ui::title("In the call")])];
        if self.room.is_none() {
            rows.push(ui::row([ui::empty_state("users", "You're not in a call", "Join a voice channel to see who's in it.")]));
        } else {
            let count = self.call.len();
            rows.push(ui::row([ui::muted(&format!("{count} {}. To mute or deafen someone, right-click them in the call.", if count == 1 { "person" } else { "people" }))]));
        }
        // A dialog takes 256 rows and cells; a row here is at most three.
        for person in self.visible().into_iter().take(40) {
            let index = self.call.iter().position(|p| p.id == person.id).unwrap_or(0);
            rows.push(self.row(person, index));
        }
        ui::dialog(ui::tree(rows));
    }

    /// The settings page: the original's settings under Buttons, then the
    /// port's own in two groups.
    fn draw_page(&self) {
        let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
        let mut rows = ui::group("Buttons", [form(&["show_chat_button", "self", "names"])]);
        rows.extend(ui::group("Over your account", [form(&["list", "most"])]));
        rows.extend(ui::group("People dialog", [form(&["button", "close"])]));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn take_call(&mut self, call: &Value) {
        self.room = call["room"].as_str().map(str::to_owned);
        self.call = people(call);
        if self.room.is_none() {
            self.call.clear();
        }
    }

    fn read_friends(&mut self) {
        if let Some(answer) = self.host.ask(method::PEOPLE_FRIENDS, json!({}), "friends") {
            self.reply("friends", answer);
        }
    }

    fn message(&mut self, index: usize) {
        let Some(person) = self.call.get(index).cloned() else { return };
        self.wanted = Some(person.id);
        if let Some(answer) = self.host.ask(method::ROOMS_LIST, json!({ "limit": 200 }), "rooms") {
            self.reply("rooms", answer);
        }
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        match (tag, answer) {
            ("call", HostReturn::Ok(call)) => {
                self.take_call(&call);
                self.draw();
            }
            ("friends", HostReturn::Ok(Value::Array(friends))) => {
                for friend in friends {
                    if let Some(id) = friend["id"].as_str() {
                        self.friends.insert(id.to_owned(), Known {
                            name: friend["name"].as_str().unwrap_or_default().to_owned(),
                            username: friend["username"].as_str().map(str::to_owned),
                            avatar: friend["avatar"].as_str().filter(|a| a.starts_with("https://")).unwrap_or_default().to_owned(),
                        });
                    }
                }
                self.draw();
            }
            ("rooms", HostReturn::Ok(Value::Array(rooms))) => {
                let Some(id) = self.wanted.take() else { return };
                let Some(person) = self.call.iter().find(|p| p.id == id).cloned() else { return };
                let mut names = vec![person.name.clone()];
                if let Some(known) = self.friends.get(&id) {
                    names.push(known.name.clone());
                    names.extend(known.username.clone());
                }
                let shown = shown_name(&person, self.friends.get(&id), "global");
                match dm_for(&rooms, &names) {
                    Some(room) => {
                        kit::post(method::DISCORD_OPEN_ROOM, json!({ "room": room }));
                        if self.dialog && self.host.boolean("close") {
                            self.dialog = false;
                            ui::clear_slot("dialog");
                        }
                    }
                    None => ui::toast(&format!(
                        "Couldn't open a DM with {shown}: there isn't one yet, so right-click them and pick Message"
                    )),
                }
            }
            ("rooms", HostReturn::Denied { reason } | HostReturn::Error { message: reason }) => {
                self.wanted = None;
                ui::toast(&format!("Couldn't read your DMs: {reason}"));
            }
            _ => {}
        }
    }

    fn widget(&mut self, id: &str) {
        match id {
            "people" | "more" => {
                self.dialog = true;
                self.draw_dialog();
            }
            _ => {
                if let Some(index) = id.strip_prefix("dm.").and_then(|n| n.parse::<usize>().ok()) {
                    self.message(index);
                }
            }
        }
    }
}

impl Plugin for Buttons {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        self.read_friends();
        if let Some(answer) = self.host.ask(method::VOICE_STATE, json!({}), "call") {
            self.reply("call", answer);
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
            self.draw();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if event.kind().to_string() == "voice_state" {
            let joined = self.room.is_none();
            self.take_call(event.payload());
            if joined && self.room.is_some() {
                // New friends since the plugin started: read them as a call starts.
                self.read_friends();
            }
            self.draw();
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Widget { slot, id, .. } if matches!(slot.as_str(), "account.panel" | "voice.panel" | "call.actions" | "dialog") => {
                self.widget(&id)
            }
            Input::Widget { slot, id, .. } if slot == "settings.page" && id == "#opened" => self.draw_page(),
            Input::Dismissed { slot } if slot == "dialog" => self.dialog = false,
            _ => {}
        }
    }
}

yapfast_plugin!(Buttons);

#[cfg(test)]
mod tests {
    use super::*;

    fn person(name: &str) -> Person {
        Person { id: "1".into(), name: name.into(), ..Person::default() }
    }

    #[test]
    fn names_follow_the_style() {
        let known = Known { name: "Ada".into(), username: Some("ada_l".into()), avatar: String::new() };
        assert_eq!(shown_name(&person("Ada"), Some(&known), "both"), "Ada / @ada_l");
        assert_eq!(shown_name(&person("Ada"), Some(&known), "username"), "@ada_l");
        assert_eq!(shown_name(&person("Ada"), Some(&known), "global"), "Ada");
        assert_eq!(shown_name(&person("Ada"), None, "username"), "Ada");
        assert_eq!(shown_name(&person(" "), None, "both"), "Someone");
        let same = Known { name: "ada".into(), username: Some("ada".into()), avatar: String::new() };
        assert_eq!(shown_name(&person("ada"), Some(&same), "both"), "ada");
    }

    #[test]
    fn a_dm_is_found_by_name_and_only_a_dm() {
        let rooms = vec![
            json!({ "id": "discord:1:2", "name": "ada", "dm": false }),
            json!({ "id": "discord:@me:5", "name": "Ada", "dm": true }),
            json!({ "id": "discord:@me:6", "name": "Ada, Bo", "dm": true }),
        ];
        assert_eq!(dm_for(&rooms, &["ada".into()]).as_deref(), Some("discord:@me:5"));
        assert_eq!(dm_for(&rooms, &["Bo".into()]), None);
        assert_eq!(dm_for(&rooms, &["".into()]), None);
    }

    #[test]
    fn people_are_read_from_the_call() {
        let call = json!({ "people": [{ "id": "1", "name": "Ada", "own": true, "muted": true }, { "name": "no id" }, 3] });
        assert_eq!(people(&call), vec![Person { id: "1".into(), name: "Ada".into(), own: true }]);
    }
}
