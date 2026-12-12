//! Voice Join Messages: a word when friends join voice.
//!
//! Re-implemented from the behaviour of Equicord's VoiceJoinMessages
//! (GPL-3.0); no code of it is used. The original listens to Discord's voice
//! state updates and writes a client-side message into the friend's DM. A
//! plugin here can't write into a conversation, and Yapfast sends no event
//! when someone in another channel joins a call, but every room
//! `rooms.list` answers carries `voice`, who is in its call now as the
//! sidebar shows them. So the plugin looks at the list every few seconds,
//! compares it with the last look, and tells the person what changed: a
//! toast (a click opens the channel), a notification or a banner line, and a
//! chime from its own assets.

use std::collections::{BTreeMap, HashMap, HashSet};

use kit::text::fill;
use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// A voice room as the sidebar lists it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Place {
    pub id: String,
    pub name: String,
    pub server: Option<String>,
    pub dm: bool,
    /// Who is in it: (id, name, own).
    pub people: Vec<(String, String, bool)>,
}

/// The voice rooms of a `rooms.list` answer, those with someone in them.
pub fn places(rooms: &Value) -> Vec<Place> {
    rooms
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|room| {
            let voice = room["voice"].as_array()?;
            if voice.is_empty() {
                return None;
            }
            Some(Place {
                id: room["id"].as_str()?.to_owned(),
                name: room["name"].as_str().unwrap_or_default().to_owned(),
                server: room["server"].as_str().map(bare),
                dm: room["dm"] == true,
                people: voice
                    .iter()
                    .filter_map(|person| {
                        Some((
                            person["id"].as_str()?.to_owned(),
                            person["name"].as_str().unwrap_or_default().to_owned(),
                            person["own"] == true,
                        ))
                    })
                    .collect(),
            })
        })
        .collect()
}

/// A server id without the network's prefix, so every answer's ids compare.
pub fn bare(id: &str) -> String {
    kit::text::server_id(id).to_owned()
}

/// Where everyone is: person to room.
pub fn whereabouts(places: &[Place]) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for place in places {
        for (id, _, own) in &place.people {
            if !own {
                out.entry(id.clone()).or_insert_with(|| place.id.clone());
            }
        }
    }
    out
}

/// What changed for one person between two looks.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Change {
    Join { person: String, room: String },
    Leave { person: String, room: String },
    Move { person: String, from: String, room: String },
}

impl Change {
    pub fn person(&self) -> &str {
        match self {
            Change::Join { person, .. } | Change::Leave { person, .. } | Change::Move { person, .. } => person,
        }
    }

    /// The room the message is about: where they are now, or where they left.
    pub fn room(&self) -> &str {
        match self {
            Change::Join { room, .. } | Change::Leave { room, .. } | Change::Move { room, .. } => room,
        }
    }
}

pub fn changes(before: &BTreeMap<String, String>, after: &BTreeMap<String, String>) -> Vec<Change> {
    let mut out = Vec::new();
    for (person, room) in after {
        match before.get(person) {
            None => out.push(Change::Join { person: person.clone(), room: room.clone() }),
            Some(from) if from != room => out.push(Change::Move { person: person.clone(), from: from.clone(), room: room.clone() }),
            _ => {}
        }
    }
    for (person, room) in before {
        if !after.contains_key(person) {
            out.push(Change::Leave { person: person.clone(), room: room.clone() });
        }
    }
    out
}

/// `a`, `a and b`, `a, b and c`.
pub fn joined(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// What follows a join: who else is there, by name, by count, or both.
pub fn company(others: &[String], members: bool, count: bool) -> String {
    if !members && !count {
        return String::new();
    }
    if others.is_empty() {
        return ", nobody else is in the voice channel".to_owned();
    }
    let mut out = String::new();
    if count {
        let n = others.len();
        out.push_str(&format!(" with {n} other member{}", if n == 1 { "" } else { "s" }));
    }
    if members {
        out.push_str(if count { ", " } else { " with " });
        let mut shown: Vec<String> = others.iter().take(10).cloned().collect();
        if others.len() > 10 {
            shown.push(format!("{} more", others.len() - 10));
        }
        out.push_str(&joined(&shown));
    }
    out
}

/// One entry of a list on the page.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Named {
    pub id: String,
    pub name: String,
}

fn read_list(value: Option<Value>) -> Vec<Named> {
    value
        .and_then(|value| value.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|entry| {
            Some(Named {
                id: entry["id"].as_str()?.to_owned(),
                name: entry["name"].as_str().unwrap_or_default().to_owned(),
            })
        })
        .collect()
}

fn write_list(list: &[Named]) -> Value {
    Value::Array(list.iter().map(|entry| json!({ "id": entry.id, "name": entry.name })).collect())
}

/// The page's lists: (storage key, heading, what an empty one means, what its picker adds).
const LISTS: [(&str, &str, &str, &str); 4] = [
    ("only", "Allowed friends", "None yet, so every friend counts.", "a friend"),
    ("never", "Ignored friends", "None yet.", "a friend"),
    ("servers", "Servers", "None yet.", "a server"),
    ("channels", "Voice channels", "None yet.", "a channel"),
];

/// A list entry's name as shown: a channel kept with the speaker sign older
/// versions put before it loses it, since its server's icon stands there.
fn shown(name: &str) -> &str {
    name.strip_prefix("🔊 ").unwrap_or(name)
}

#[derive(Default)]
struct Messages {
    host: Host,
    /// The last look: person to room, and the rooms by id.
    last: Option<BTreeMap<String, String>>,
    rooms: HashMap<String, Place>,
    friends: Vec<Named>,
    blocked: HashSet<String>,
    servers: Vec<Named>,
    /// Friends' avatars and servers' icons by id, for the page's lists.
    pictures: HashMap<String, String>,
    /// Looks since the friends were read.
    looks: u32,
    /// The picker's choice per list, by label.
    choosing: HashMap<String, String>,
    interval: i64,
}

impl Messages {
    fn list(&self, key: &str) -> Vec<Named> {
        read_list(self.host.get::<Value>(key))
    }

    fn start_timer(&mut self) {
        let interval = self.host.integer("interval").clamp(2, 120);
        if interval == self.interval {
            return;
        }
        if self.interval != 0 {
            kit::post(method::TIMERS_CANCEL, json!({ "tag": "look" }));
        }
        self.interval = interval;
        kit::post(method::TIMERS_EVERY, json!({ "interval_ms": interval * 1000, "tag": "look" }));
    }

    fn ask(&mut self, method: &str, payload: Value, tag: &str) {
        if let Some(answer) = self.host.ask(method, payload, tag) {
            self.reply(tag, answer);
        }
    }

    fn read_people(&mut self) {
        self.looks = 0;
        self.ask(method::PEOPLE_FRIENDS, json!({}), "friends");
        if self.host.boolean("ignore_blocked") {
            self.ask(method::PEOPLE_BLOCKED, json!({}), "blocked");
        }
    }

    fn look(&mut self) {
        self.looks += 1;
        if self.looks >= 12 {
            self.read_people();
        }
        self.ask(method::ROOMS_LIST, json!({ "limit": 200 }), "rooms");
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        let HostReturn::Ok(value) = answer else { return };
        match tag {
            "friends" => {
                self.keep_pictures(&value, "avatar");
                self.friends = read_list(Some(value));
                self.friends.sort_by_key(|friend| friend.name.to_lowercase());
            }
            "blocked" => {
                self.blocked = read_list(Some(value)).into_iter().map(|person| person.id).collect();
            }
            "servers" => {
                self.keep_pictures(&value, "icon");
                let mut servers: Vec<Named> = read_list(Some(value));
                for server in &mut servers {
                    server.id = bare(&server.id);
                }
                servers.sort_by_key(|server| server.name.to_lowercase());
                self.servers = servers;
                self.draw_page();
            }
            "rooms" => self.compare(&value),
            _ => {}
        }
    }

    /// The new look against the last: what to say.
    fn keep_pictures(&mut self, list: &Value, key: &str) {
        for entry in list.as_array().into_iter().flatten() {
            if let (Some(id), Some(picture)) = (entry["id"].as_str(), entry[key].as_str().filter(|p| p.starts_with("https://"))) {
                self.pictures.insert(bare(id), picture.to_owned());
            }
        }
    }

    /// The picture before a list's entry: a person's avatar, a server's icon,
    /// or a channel's server's icon.
    fn picture(&self, key: &str, id: &str) -> String {
        let id = if key == "channels" { server_of(id).unwrap_or_default() } else { id.to_owned() };
        self.pictures.get(&id).cloned().unwrap_or_default()
    }

    fn compare(&mut self, rooms: &Value) {
        let found = places(rooms);
        self.remember(&found);
        let now = whereabouts(&found);
        let before = self.rooms.clone();
        self.rooms = found.iter().map(|place| (place.id.clone(), place.clone())).collect();
        let last = self.last.replace(now.clone());
        let changes = match last {
            Some(last) => changes(&last, &now),
            None if self.host.boolean("startup") => changes(&BTreeMap::new(), &now),
            None => return,
        };
        // Where this account is, by the rooms that list it.
        let mine: HashSet<String> = found
            .iter()
            .filter(|place| place.people.iter().any(|(_, _, own)| *own))
            .map(|place| place.id.clone())
            .collect();
        let lines: Vec<(String, String, &'static str)> = changes
            .iter()
            .filter(|change| self.wanted(change, &mine))
            .filter_map(|change| self.line(change, &before).map(|(text, kind)| (text, change.room().to_owned(), kind)))
            .collect();
        self.tell(lines);
    }

    /// The voice channels seen, for the channel picker.
    fn remember(&mut self, found: &[Place]) {
        let mut seen = self.list("seen");
        let mut grew = false;
        for place in found.iter().filter(|place| !place.dm) {
            let label = self.place_label(place);
            match seen.iter_mut().find(|entry| entry.id == place.id) {
                Some(entry) if entry.name == label => {}
                Some(entry) => {
                    entry.name = label;
                    grew = true;
                }
                None => {
                    seen.push(Named { id: place.id.clone(), name: label });
                    grew = true;
                }
            }
        }
        if grew {
            if seen.len() > 200 {
                seen.drain(..seen.len() - 200);
            }
            self.host.put("seen", &write_list(&seen));
        }
    }

    fn server_name(&self, server: &str) -> Option<String> {
        self.servers.iter().find(|entry| entry.id == server).map(|entry| entry.name.clone())
    }

    fn place_label(&self, place: &Place) -> String {
        match place.server.as_deref().and_then(|server| self.server_name(server)) {
            Some(server) => format!("{} · {server}", place.name),
            None => place.name.clone(),
        }
    }

    fn wanted(&self, change: &Change, mine: &HashSet<String>) -> bool {
        let kind = match change {
            Change::Join { .. } => "join",
            Change::Leave { .. } => "leave",
            Change::Move { .. } => "move",
        };
        if !self.host.boolean(kind) {
            return false;
        }
        let person = change.person();
        let listed = |key: &str| self.list(key).iter().any(|entry| entry.id == person);
        if self.host.string("who") != "everyone" {
            if !self.friends.iter().any(|friend| friend.id == person) {
                return false;
            }
            let only = self.list("only");
            if !only.is_empty() && !only.iter().any(|entry| entry.id == person) {
                return false;
            }
        }
        if listed("never") {
            return false;
        }
        if self.host.boolean("ignore_blocked") && self.blocked.contains(person) {
            return false;
        }
        let room = change.room();
        if !self.host.boolean("same_channel") && mine.contains(room) {
            return false;
        }
        let place = self.rooms.get(room);
        let dm = place.is_some_and(|place| place.dm) || room.contains(":@me:");
        if dm {
            return self.host.boolean("dm_calls");
        }
        let server = place.and_then(|place| place.server.clone()).or_else(|| server_of(room));
        let in_lists = self.list("channels").iter().any(|entry| entry.id == room)
            || server.is_some_and(|server| self.list("servers").iter().any(|entry| entry.id == server));
        if self.host.string("places") == "allow" { in_lists } else { !in_lists }
    }

    /// The words for one change; `before` holds the rooms as they were, for
    /// one somebody left.
    fn line(&self, change: &Change, before: &HashMap<String, Place>) -> Option<(String, &'static str)> {
        let room_of = |id: &str| self.rooms.get(id).or_else(|| before.get(id));
        let place = room_of(change.room());
        let person = change.person();
        let name = [place, room_of(match change { Change::Move { from, .. } => from, _ => change.room() })]
            .into_iter()
            .flatten()
            .flat_map(|place| place.people.iter())
            .find(|(id, _, _)| id == person)
            .map(|(_, name, _)| name.clone())
            .filter(|name| !name.is_empty())
            .or_else(|| self.friends.iter().find(|friend| friend.id == person).map(|friend| friend.name.clone()))
            .unwrap_or_else(|| "Someone".to_owned());
        let channel = place.map_or_else(|| "a voice channel".to_owned(), |place| {
            if place.dm { format!("a call in {}", place.name) } else { place.name.clone() }
        });
        let server = place.and_then(|place| place.server.as_deref()).and_then(|server| self.server_name(server)).unwrap_or_default();
        let (key, kind) = match change {
            Change::Join { .. } => ("join_text", "join"),
            Change::Leave { .. } => ("leave_text", "leave"),
            Change::Move { .. } => ("move_text", "move"),
        };
        let from = match change {
            Change::Move { from, .. } => room_of(from).map(|place| place.name.clone()).unwrap_or_default(),
            _ => String::new(),
        };
        let template = self.host.string(key);
        if template.trim().is_empty() {
            return None;
        }
        let mut text = fill(&template, &[("user", &name), ("channel", &channel), ("server", &server), ("from", &from)]);
        if !matches!(change, Change::Leave { .. }) {
            let others: Vec<String> = place
                .map(|place| place.people.iter().filter(|(id, _, _)| id != person).map(|(_, name, own)| if *own { "you".to_owned() } else { name.clone() }).collect())
                .unwrap_or_default();
            text.push_str(&company(&others, self.host.boolean("members"), self.host.boolean("count")));
        }
        Some((text, kind))
    }

    fn tell(&self, lines: Vec<(String, String, &'static str)>) {
        if lines.is_empty() {
            return;
        }
        let most = self.host.integer("most").clamp(1, 50) as usize;
        let (toast, notify, notice) = (self.host.boolean("toast"), self.host.boolean("notify"), self.host.boolean("notice"));
        for (text, room, _) in lines.iter().take(most) {
            if toast {
                // A click on it opens the channel.
                ui::toast_with(text, Some(room), "voice");
            }
            if notify {
                kit::post(method::NOTIFY_SEND, json!({ "text": ui::clip(text, 400), "room": room }));
            }
            if notice {
                ui::notice(text);
            }
        }
        if lines.len() > most {
            let rest = format!("{} more voice changes", lines.len() - most);
            if toast {
                ui::toast(&rest);
            }
            if notify {
                kit::post(method::NOTIFY_SEND, json!({ "text": rest }));
            }
            if notice {
                ui::notice(&rest);
            }
        }
        if self.host.boolean("sound") {
            let kind = lines[0].2;
            kit::post(method::AUDIO_PLAY, json!({ "asset": kind, "volume": self.host.integer("volume").clamp(0, 100) }));
        }
    }

    /// What each list's picker offers, as (label, entry).
    fn candidates(&self, key: &str) -> Vec<(String, Named)> {
        let pool: Vec<Named> = match key {
            "only" | "never" => self.friends.clone(),
            "servers" => self.servers.clone(),
            _ => self.list("seen"),
        };
        let taken = self.list(key);
        let mut out: Vec<(String, Named)> = Vec::new();
        for entry in pool.into_iter().filter(|entry| !taken.iter().any(|t| t.id == entry.id)) {
            let mut label = if entry.name.trim().is_empty() { entry.id.clone() } else { shown(&entry.name).to_owned() };
            if out.iter().any(|(l, _)| *l == label) {
                label = format!("{label} ({})", entry.id);
            }
            out.push((label, entry));
            if out.len() >= 100 {
                break;
            }
        }
        out
    }

    fn draw_page(&self) {
        let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
        // The original's settings first, in its order, its typed lists of
        // friends' IDs as pickers; then what this port adds.
        let mut rows = vec![form(&["join", "members", "count", "same_channel", "notify"])];
        let block = |rows: &mut Vec<Value>, key: &str| {
            let (_, title, empty, singular) = LISTS.iter().find(|(k, ..)| *k == key).copied().unwrap_or(LISTS[0]);
            let entries = self.list(key);
            let people = matches!(key, "only" | "never");
            let caption = if entries.is_empty() { title.to_owned() } else { format!("{title} \u{b7} {}", entries.len()) };
            rows.push(ui::row([ui::caption(&caption)]));
            // The original's descriptions of its two lists.
            match key {
                "only" => rows.push(ui::row([ui::muted("Friends you want to receive join messages from")])),
                "never" => rows.push(ui::row([ui::muted("Friends you don't want to receive join messages from")])),
                _ => {}
            }
            if entries.is_empty() {
                rows.push(ui::row([ui::muted(empty)]));
            }
            for (index, entry) in entries.iter().take(40).enumerate() {
                rows.push(ui::row([ui::list_row(
                    &self.picture(key, &entry.id),
                    shown(&entry.name),
                    "",
                    people,
                    [ui::ghost(&format!("remove.{key}.{index}"), "Remove")],
                )]));
            }
            let candidates = self.candidates(key);
            if candidates.is_empty() {
                rows.push(ui::row([ui::muted(match key {
                    "channels" => "Voice channels show up here once someone has been in them while the plugin runs.",
                    "servers" => "Reading your servers…",
                    _ => "No more friends to add.",
                })]));
            } else {
                let options: Vec<(String, String)> =
                    candidates.iter().map(|(label, entry)| (label.clone(), self.picture(key, &entry.id))).collect();
                let labels: Vec<&str> = candidates.iter().map(|(label, _)| label.as_str()).collect();
                let chosen = self.choosing.get(key).filter(|c| labels.contains(&c.as_str())).cloned().unwrap_or_else(|| labels[0].to_owned());
                rows.push(ui::row([ui::setting_with(&format!("Add {singular}"), "", [
                    ui::picker_with_icons(&format!("pick.{key}"), "", &options, &chosen),
                    ui::small(ui::secondary(&format!("add.{key}"), "Add")),
                ])]));
            }
        };
        block(&mut rows, "only");
        block(&mut rows, "never");
        rows.push(form(&["ignore_blocked"]));
        // What this port adds, in groups of their own.
        rows.extend(ui::group("Whose joins and where", [form(&["who", "places", "dm_calls"])]));
        block(&mut rows, "servers");
        block(&mut rows, "channels");
        rows.extend(ui::group("Messages", [form(&["join_text", "leave", "leave_text", "move", "move_text"])]));
        rows.extend(ui::group("How you're told", [form(&["toast", "notice", "sound", "volume", "interval", "most", "startup"])]));
        rows.push(ui::row([ui::setting_with("Try it", "Shows an example message and plays the chime.", [
            ui::small(ui::secondary("try", "Show an example")),
            ui::small(ui::secondary("listen", "Play the chime")),
        ])]));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn page_input(&mut self, id: &str, value: &str) {
        if id == "#opened" {
            self.ask(method::SERVERS_LIST, json!({}), "servers");
            self.draw_page();
            return;
        }
        if id == "try" {
            let text = fill(&self.host.string("join_text"), &[("user", "Ada"), ("channel", "Lounge"), ("server", "Book Club"), ("from", "")]);
            let text = format!("{text}{}", company(&["Bo".to_owned(), "Cy".to_owned()], self.host.boolean("members"), self.host.boolean("count")));
            ui::toast(&text);
            return;
        }
        if id == "listen" {
            kit::post(method::AUDIO_PLAY, json!({ "asset": "join", "volume": self.host.integer("volume").clamp(0, 100) }));
            return;
        }
        if let Some(key) = id.strip_prefix("pick.") {
            self.choosing.insert(key.to_owned(), value.to_owned());
            return;
        }
        if let Some(key) = id.strip_prefix("add.") {
            let candidates = self.candidates(key);
            let chosen = self.choosing.get(key).cloned();
            let pick = candidates.iter().find(|(label, _)| Some(label) == chosen.as_ref()).or(candidates.first());
            if let Some((_, entry)) = pick {
                let mut list = self.list(key);
                list.push(entry.clone());
                self.host.put(key, &write_list(&list));
                self.choosing.remove(key);
            }
            self.draw_page();
            return;
        }
        if let Some(rest) = id.strip_prefix("remove.")
            && let Some((key, index)) = rest.rsplit_once('.')
            && let Ok(index) = index.parse::<usize>()
        {
            let mut list = self.list(key);
            if index < list.len() {
                list.remove(index);
                self.host.put(key, &write_list(&list));
            }
            self.draw_page();
        }
    }
}

/// The server of a Discord channel's room id, `discord:<server>:<channel>`.
pub fn server_of(room: &str) -> Option<String> {
    let (server, _) = room.strip_prefix("discord:")?.split_once(':')?;
    (server != "@me").then(|| server.to_owned())
}

impl Plugin for Messages {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.read_people();
        self.ask(method::SERVERS_LIST, json!({}), "servers");
        self.start_timer();
        // The first look is the baseline: who is in voice already isn't news.
        self.look();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        if answers.settings.iter().any(|key| key == "interval") {
            self.start_timer();
        }
        if answers.settings.iter().any(|key| key == "ignore_blocked") {
            self.read_people();
        }
        for (tag, answer) in answers.replies {
            self.reply(&tag, answer);
        }
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag == "look" {
            self.look();
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        if let Input::Widget { slot, id, value, .. } = input
            && slot == "settings.page"
        {
            self.page_input(&id, &value);
        }
    }
}

yapfast_plugin!(Messages);

#[cfg(test)]
mod tests {
    use super::*;

    fn map(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
    }

    #[test]
    fn joins_leaves_and_moves() {
        let before = map(&[("1", "a"), ("2", "a"), ("3", "b")]);
        let after = map(&[("1", "a"), ("3", "a"), ("4", "b")]);
        let mut got = changes(&before, &after);
        got.sort();
        assert_eq!(got, vec![
            Change::Join { person: "4".into(), room: "b".into() },
            Change::Leave { person: "2".into(), room: "a".into() },
            Change::Move { person: "3".into(), from: "b".into(), room: "a".into() },
        ]);
    }

    #[test]
    fn rooms_without_anyone_and_own_people_are_left_out() {
        let rooms = json!([
            { "id": "discord:1:2", "name": "general", "server": "1" },
            { "id": "discord:1:9", "name": "Lounge", "server": "1", "voice": [
                { "id": "10", "name": "Me", "own": true }, { "id": "11", "name": "Ada" } ] },
            { "id": "discord:@me:5", "name": "Bo", "dm": true, "voice": [{ "id": "12", "name": "Bo" }] },
            "nonsense"
        ]);
        let found = places(&rooms);
        assert_eq!(found.len(), 2);
        assert!(found[1].dm);
        assert_eq!(whereabouts(&found), map(&[("11", "discord:1:9"), ("12", "discord:@me:5")]));
        assert_eq!(server_of("discord:1:9").as_deref(), Some("1"));
        assert_eq!(server_of("discord:@me:5"), None);
    }

    #[test]
    fn company_reads_like_a_sentence() {
        let names: Vec<String> = ["Bo", "Cy", "Di"].iter().map(|s| s.to_string()).collect();
        assert_eq!(company(&names, true, false), " with Bo, Cy and Di");
        assert_eq!(company(&names[..1], false, true), " with 1 other member");
        assert_eq!(company(&names, true, true), " with 3 other members, Bo, Cy and Di");
        assert_eq!(company(&[], true, false), ", nobody else is in the voice channel");
        assert_eq!(company(&names, false, false), "");
    }
}
