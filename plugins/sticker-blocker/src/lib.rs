//! Sticker Blocker: stickers you don't want to see, hidden.
//!
//! Re-implemented from the behaviour of Equicord's StickerBlocker (GPL-3.0);
//! no code of it is used. Yapfast tells a decoration which stickers a message
//! carries, by id; a sticker this plugin hides is taken out of view with
//! `hide_media`, which hides the message's pictures and files with it, and a
//! small card says what was hidden, with Unblock and Show once.

use std::collections::{BTreeMap, HashSet};

use kit::text::{discord_id, room_parts};
use kit::{Decorate, DecorateRequest, Decoration, Host, ui};
use serde::{Deserialize, Serialize};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// Sticker and people names learned from messages, the newest kept.
const NAMES: usize = 2000;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Named {
    pub id: String,
    pub name: String,
}

/// What is hidden and what always shows.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Lists {
    /// Stickers hidden wherever they are.
    pub blocked: Vec<Named>,
    /// Stickers that always show, whatever else says.
    pub allowed: Vec<Named>,
    /// People whose stickers are hidden.
    pub people: Vec<Named>,
    /// Servers where every sticker is hidden.
    pub servers: Vec<Named>,
}

/// Why a sticker is hidden.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Blocked,
    All,
    Person,
    Server,
}

fn has(list: &[Named], id: &str) -> bool {
    list.iter().any(|entry| entry.id == id)
}

impl Lists {
    pub fn list(&self, name: &str) -> &Vec<Named> {
        match name {
            "allowed" => &self.allowed,
            "people" => &self.people,
            "servers" => &self.servers,
            _ => &self.blocked,
        }
    }

    pub fn list_mut(&mut self, name: &str) -> &mut Vec<Named> {
        match name {
            "allowed" => &mut self.allowed,
            "people" => &mut self.people,
            "servers" => &mut self.servers,
            _ => &mut self.blocked,
        }
    }

    /// Whether a sticker in a message by `author` in `server` is hidden, and why.
    pub fn hides(&self, block_all: bool, sticker: &str, author: &str, server: Option<&str>) -> Option<Why> {
        if has(&self.allowed, sticker) {
            return None;
        }
        if has(&self.blocked, sticker) {
            return Some(Why::Blocked);
        }
        if !author.is_empty() && has(&self.people, author) {
            return Some(Why::Person);
        }
        if let Some(server) = server
            && has(&self.servers, server)
        {
            return Some(Why::Server);
        }
        block_all.then_some(Why::All)
    }

    /// Adds or takes away one entry; whether it is listed now.
    pub fn toggle(&mut self, list: &str, entry: Named) -> bool {
        let items = self.list_mut(list);
        if let Some(at) = items.iter().position(|item| item.id == entry.id) {
            items.remove(at);
            false
        } else {
            items.push(entry);
            true
        }
    }

    /// A sticker shown or hidden from its menu: one that hides now shows (it
    /// leaves the blocklist, and joins the always-shown when another rule
    /// still hides it); one that shows is blocked.
    pub fn flip_sticker(&mut self, block_all: bool, sticker: Named, author: &str, server: Option<&str>) -> bool {
        if self.hides(block_all, &sticker.id, author, server).is_some() {
            self.blocked.retain(|entry| entry.id != sticker.id);
            if self.hides(block_all, &sticker.id, author, server).is_some() {
                self.allowed.push(sticker);
            }
            false
        } else {
            self.allowed.retain(|entry| entry.id != sticker.id);
            if !has(&self.blocked, &sticker.id) {
                self.blocked.push(sticker);
            }
            true
        }
    }
}

/// Labels for a drop-down, each once: a name seen twice gets its id's end.
pub fn labels(entries: &[Named]) -> Vec<String> {
    entries
        .iter()
        .map(|entry| {
            let twice = entries.iter().filter(|other| other.name == entry.name).count() > 1;
            if twice {
                let tail: String = entry.id.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect();
                format!("{} · {tail}", entry.name)
            } else {
                entry.name.clone()
            }
        })
        .collect()
}

/// Servers named by their channels, for a Yapfast without `servers.list`:
/// "Server · #general, #memes +3".
pub fn servers_of_rooms(rooms: &[Value]) -> Vec<Named> {
    let mut servers: Vec<Named> = Vec::new();
    for room in rooms {
        let Some(server) = room["server"].as_str() else { continue };
        if server == "@me" || servers.iter().any(|entry| entry.id == server) {
            continue;
        }
        let names: Vec<&str> = rooms.iter().filter(|other| other["server"] == server).filter_map(|other| other["name"].as_str()).collect();
        let name = match names.len() {
            0 => format!("Server {server}"),
            1 | 2 => format!("Server · {}", names.iter().map(|name| format!("#{name}")).collect::<Vec<_>>().join(", ")),
            more => format!("Server · #{}, #{} +{}", names[0], names[1], more - 2),
        };
        servers.push(Named { id: server.to_owned(), name });
    }
    servers
}

/// The most options a drop-down takes.
const OPTIONS: usize = 64;

/// The entries whose name holds the search, at most a drop-down's worth, and
/// how many more match.
pub fn narrowed(from: &[Named], find: &str) -> (Vec<Named>, usize) {
    let find = find.trim().to_lowercase();
    let matching: Vec<Named> = from.iter().filter(|entry| find.is_empty() || entry.name.to_lowercase().contains(&find)).cloned().collect();
    let more = matching.len().saturating_sub(OPTIONS);
    (matching.into_iter().take(OPTIONS).collect(), more)
}

#[derive(Default)]
struct Blocker {
    host: Host,
    lists: Lists,
    names: BTreeMap<String, String>,
    people_names: BTreeMap<String, String>,
    shown_once: HashSet<String>,
    // The page's pickers.
    servers: Vec<Named>,
    stickers: BTreeMap<String, Vec<Named>>,
    people: Vec<Named>,
    chosen: BTreeMap<String, String>,
    /// What each picker's search holds.
    finding: BTreeMap<String, String>,
    /// Pictures for the lists and pickers, by id: servers' icons, people's
    /// avatars and stickers' own pictures, as Yapfast's answers carry them.
    pictures: BTreeMap<String, String>,
    /// The sticker menu was asked about this id before its server was known.
    page_open: bool,
}

impl Blocker {
    fn save(&mut self) {
        let lists = self.lists.clone();
        self.host.put("lists", &lists);
        kit::redecorate();
        if self.page_open {
            self.draw_page();
        }
    }

    fn sticker_name(&self, id: &str) -> String {
        if let Some(name) = self.names.get(id) {
            return name.clone();
        }
        self.stickers.values().flatten().find(|entry| entry.id == id).map(|entry| entry.name.clone()).unwrap_or_else(|| format!("Sticker {id}"))
    }

    fn learn(&mut self, id: &str, name: &str) {
        if id.is_empty() || name.is_empty() {
            return;
        }
        if self.names.len() >= NAMES && !self.names.contains_key(id) {
            if let Some(first) = self.names.keys().next().cloned() {
                self.names.remove(&first);
            }
        }
        self.names.insert(id.to_owned(), name.to_owned());
        // A sticker blocked by id alone takes its name once one is seen.
        let mut renamed = false;
        for list in [&mut self.lists.blocked, &mut self.lists.allowed] {
            for entry in list.iter_mut().filter(|entry| entry.id == id && entry.name.starts_with("Sticker ")) {
                entry.name = name.to_owned();
                renamed = true;
            }
        }
        if renamed {
            let lists = self.lists.clone();
            self.host.put("lists", &lists);
        }
    }

    fn ask(&mut self, method: &str, payload: Value, tag: &str) {
        if let Some(answer) = self.host.ask(method, payload, tag) {
            self.reply(tag, answer);
        }
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        // A Yapfast from before `servers.list` names servers by their rooms.
        if tag == "servers" && matches!(answer, HostReturn::Unsupported) {
            self.ask(method::ROOMS_LIST, json!({ "limit": 400 }), "rooms");
            return;
        }
        let HostReturn::Ok(value) = answer else { return };
        match tag {
            "rooms" => {
                let rooms = value.as_array().cloned().unwrap_or_default();
                self.servers = servers_of_rooms(&rooms);
            }
            "servers" => {
                self.servers = value
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|server| Some(Named { id: server["id"].as_str()?.to_owned(), name: server["name"].as_str().unwrap_or("Server").to_owned() }))
                    .collect();
                for server in value.as_array().into_iter().flatten() {
                    self.keep_picture(server["id"].as_str(), server["icon"].as_str());
                }
                self.servers.sort_by_key(|server| server.name.to_lowercase());
            }
            "friends" | "blocked" => {
                for person in value.as_array().into_iter().flatten() {
                    let Some(id) = person["id"].as_str().and_then(discord_id) else { continue };
                    let name = person["name"].as_str().or(person["username"].as_str()).unwrap_or(id).to_owned();
                    self.people_names.insert(id.to_owned(), name);
                    self.keep_picture(Some(id), person["avatar"].as_str());
                }
                self.refresh_people();
            }
            _ => {
                if let Some(server) = tag.strip_prefix("details:") {
                    let list: Vec<Named> = value["stickers"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|sticker| Some(Named { id: sticker["id"].as_str()?.to_owned(), name: sticker["name"].as_str().unwrap_or("sticker").to_owned() }))
                        .collect();
                    for sticker in &list {
                        self.names.entry(sticker.id.clone()).or_insert_with(|| sticker.name.clone());
                    }
                    for sticker in value["stickers"].as_array().into_iter().flatten() {
                        self.keep_picture(sticker["id"].as_str(), sticker["url"].as_str());
                    }
                    self.stickers.insert(server.to_owned(), list);
                }
            }
        }
        if self.page_open {
            self.draw_page();
        }
    }

    fn refresh_people(&mut self) {
        self.people = self.people_names.iter().map(|(id, name)| Named { id: id.clone(), name: name.clone() }).collect();
        self.people.sort_by_key(|person| person.name.to_lowercase());
    }

    fn open_page(&mut self) {
        self.page_open = true;
        self.refresh_people();
        self.ask(method::SERVERS_LIST, json!({}), "servers");
        self.ask(method::PEOPLE_FRIENDS, json!({}), "friends");
        self.ask(method::PEOPLE_BLOCKED, json!({}), "blocked");
        self.draw_page();
    }

    /// What a picker offers under its search: `servers`, `people`, or a
    /// sticker picker's `<list>.server`.
    fn offered(&self, key: &str) -> (Vec<Named>, usize) {
        let from = if key == "people" { &self.people } else { &self.servers };
        narrowed(from, self.finding.get(key).map(String::as_str).unwrap_or(""))
    }

    /// Keeps an `https://` picture for `id`, at most `NAMES` of them.
    fn keep_picture(&mut self, id: Option<&str>, picture: Option<&str>) {
        let (Some(id), Some(picture)) = (id, picture) else { return };
        if picture.starts_with("https://") && (self.pictures.len() < NAMES || self.pictures.contains_key(id)) {
            self.pictures.insert(id.to_owned(), picture.to_owned());
        }
    }

    fn picture(&self, id: &str) -> String {
        self.pictures.get(id).cloned().unwrap_or_default()
    }

    /// Picker options, each with its picture.
    fn options(&self, entries: &[Named]) -> Vec<(String, String)> {
        labels(entries).into_iter().zip(entries).map(|(label, entry)| (label, self.picture(&entry.id))).collect()
    }

    /// A search field over a picker, when it has more than a drop-down takes
    /// or a search is typed.
    fn search_rows(&self, key: &str, more: usize, what: &str) -> Vec<Value> {
        let finding = self.finding.get(key).cloned().unwrap_or_default();
        let mut rows = Vec::new();
        if more > 0 || !finding.is_empty() {
            rows.push(ui::row([ui::input(&format!("find.{key}"), &format!("Search for {what}"), &finding)]));
        }
        if more > 0 {
            rows.push(ui::row([ui::muted(&format!("{more} more: search to find them."))]));
        }
        rows
    }

    /// The server a sticker picker shows, asking for its stickers once.
    fn picker_server(&mut self, list: &str) -> Option<Named> {
        let label = self.chosen.get(&format!("{list}.server")).cloned();
        let (servers, _) = self.offered(&format!("{list}.server"));
        let names = labels(&servers);
        let at = label.and_then(|label| names.iter().position(|name| *name == label)).unwrap_or(0);
        let server = servers.get(at).cloned()?;
        if !self.stickers.contains_key(&server.id) {
            self.stickers.insert(server.id.clone(), Vec::new());
            self.ask(method::SERVERS_DETAILS, json!({ "server": server.id }), &format!("details:{}", server.id));
        }
        Some(server)
    }

    /// A list's caption and its entries, each with its picture and Remove,
    /// or `empty` when it has none.
    fn list_rows(&self, list: &str, title: &str, empty: Value) -> Vec<Value> {
        let entries = self.lists.list(list);
        let caption = if entries.is_empty() { title.to_owned() } else { format!("{title} \u{b7} {}", entries.len()) };
        let mut rows = vec![ui::row([ui::caption(&caption)])];
        if entries.is_empty() {
            rows.push(ui::row([empty]));
        }
        for (index, entry) in entries.iter().enumerate() {
            rows.push(ui::row([ui::list_row(
                &self.picture(&entry.id),
                &entry.name,
                "",
                list == "people",
                [ui::ghost(&format!("remove.{list}.{index}"), "Remove")],
            )]));
        }
        rows
    }

    fn sticker_picker(&mut self, list: &str) -> Vec<Value> {
        let key = format!("{list}.server");
        let (offered, more) = self.offered(&key);
        let mut rows = self.search_rows(&key, more, "a server");
        let Some(server) = self.picker_server(list) else {
            rows.push(ui::row([ui::muted(if self.servers.is_empty() { "Your servers load here. You can also right-click a sticker in a message." } else { "No server matches the search." })]));
            return rows;
        };
        let servers = self.options(&offered);
        let server_label = servers[offered.iter().position(|s| s.id == server.id).unwrap_or(0)].0.clone();
        rows.push(ui::row([ui::setting("Add a sticker from", "", ui::picker_with_icons(&format!("pick.{list}.server"), "", &servers, &server_label))]));
        let stickers = self.stickers.get(&server.id).cloned().unwrap_or_default();
        if stickers.is_empty() {
            rows.push(ui::row([ui::muted("No stickers in this server, or they are still loading.")]));
        } else {
            let options = self.options(&stickers);
            let chosen = self.chosen.get(&format!("{list}.sticker")).filter(|label| options.iter().any(|(name, _)| name == *label)).cloned().unwrap_or_else(|| options[0].0.clone());
            rows.push(ui::row([ui::setting_with("Sticker", "", [
                ui::picker_with_icons(&format!("pick.{list}.sticker"), "", &options, &chosen),
                ui::small(ui::secondary(&format!("add.{list}"), "Add")),
            ])]));
        }
        rows
    }

    fn simple_picker(&self, list: &str, label: &str, what: &str, none: &str) -> Vec<Value> {
        let (from, more) = self.offered(list);
        let mut rows = self.search_rows(list, more, what);
        if from.is_empty() {
            let searched = self.finding.get(list).is_some_and(|find| !find.trim().is_empty());
            rows.push(ui::row([ui::muted(if searched { "Nothing matches the search." } else { none })]));
            return rows;
        }
        let options = self.options(&from);
        let chosen = self.chosen.get(list).filter(|value| options.iter().any(|(name, _)| name == *value)).cloned().unwrap_or_else(|| options[0].0.clone());
        rows.push(ui::row([ui::setting_with(label, "", [
            ui::picker_with_icons(&format!("pick.{list}"), "", &options, &chosen),
            ui::small(ui::secondary(&format!("add.{list}"), "Add")),
        ])]));
        rows
    }

    fn draw_page(&mut self) {
        // The switches are the manifest's settings, drawn by Yapfast's own
        // form: a form only draws as a row of the page itself.
        // The original's three switches, then its Blocked Stickers (a list
        // here), then what the port adds.
        let mut rows = vec![ui::row([ui::settings_form(&["picture", "line", "button"])])];
        rows.extend(self.list_rows("blocked", "Blocked Stickers", ui::muted(
            "None yet. Right-click a sticker in a message and pick Hide or show this sticker, or add one here.",
        )));
        rows.extend(self.sticker_picker("blocked"));
        rows.push(ui::row([ui::muted("Hiding a sticker hides its message's pictures and files too: Yapfast hides a message's media together.")]));
        rows.push(ui::row([ui::settings_form(&["block_all", "spare_own"])]));
        rows.extend(self.list_rows("allowed", "Always shown", ui::muted("None yet. These show even where stickers are hidden, and while every sticker is.")));
        rows.extend(self.sticker_picker("allowed"));
        rows.extend(self.list_rows("people", "People whose stickers are hidden", ui::muted("Nobody yet. You can also use a person's menu.")));
        rows.extend(self.simple_picker("people", "Add a person", "a person", "Your friends, the people you blocked and those whose messages you saw while this plugin ran show up here."));
        rows.extend(self.list_rows("servers", "Servers where stickers are hidden", ui::muted("None yet. You can also use a server's menu.")));
        rows.extend(self.simple_picker("servers", "Add a server", "a server", "Your servers load here."));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn page_input(&mut self, id: &str, value: &str) {
        if id == "#opened" {
            self.open_page();
            return;
        }
        if let Some(key) = id.strip_prefix("find.") {
            self.finding.insert(key.to_owned(), value.to_owned());
            self.draw_page();
            return;
        }
        if let Some(what) = id.strip_prefix("pick.") {
            self.chosen.insert(what.to_owned(), value.to_owned());
            if what.ends_with(".server") {
                self.draw_page();
            }
            return;
        }
        if let Some(list) = id.strip_prefix("add.") {
            let entry = match list {
                "blocked" | "allowed" => {
                    let Some(server) = self.picker_server(list) else { return };
                    let stickers = self.stickers.get(&server.id).cloned().unwrap_or_default();
                    let names = labels(&stickers);
                    let label = self.chosen.get(&format!("{list}.sticker")).cloned();
                    let at = label.and_then(|label| names.iter().position(|name| *name == label)).unwrap_or(0);
                    stickers.get(at).cloned()
                }
                "people" | "servers" => {
                    let (from, _) = self.offered(list);
                    let names = labels(&from);
                    let label = self.chosen.get(list).cloned();
                    let at = label.and_then(|label| names.iter().position(|name| *name == label)).unwrap_or(0);
                    from.get(at).cloned()
                }
                _ => None,
            };
            let Some(entry) = entry else { return };
            let items = self.lists.list_mut(list);
            if !has(items, &entry.id) {
                items.push(entry);
            }
            self.save();
            return;
        }
        if let Some(rest) = id.strip_prefix("remove.") {
            let Some((list, index)) = rest.split_once('.') else { return };
            let Ok(index) = index.parse::<usize>() else { return };
            let items = self.lists.list_mut(list);
            if index < items.len() {
                items.remove(index);
            }
            self.save();
            return;
        }
    }

    fn menu(&mut self, action: &str, target: &str) {
        let block_all = self.host.boolean("block_all");
        match action {
            "sticker" => {
                let id = discord_id(target).unwrap_or(target).to_owned();
                let name = self.sticker_name(&id);
                let hidden = self.lists.flip_sticker(block_all, Named { id, name: name.clone() }, "", None);
                ui::toast(&if hidden { format!("{name} is hidden now") } else { format!("{name} shows again") });
                self.save();
            }
            "person" => {
                let id = discord_id(target).unwrap_or(target).to_owned();
                let name = self.person_name(&id);
                let on = self.lists.toggle("people", Named { id, name: name.clone() });
                ui::toast(&if on { format!("{name}'s stickers are hidden now") } else { format!("{name}'s stickers show again") });
                self.save();
            }
            "server" => {
                let id = discord_id(target).unwrap_or(target).to_owned();
                let name = self.servers.iter().find(|server| server.id == id).map(|server| server.name.clone()).unwrap_or_else(|| format!("Server {id}"));
                let on = self.lists.toggle("servers", Named { id, name: name.clone() });
                ui::toast(&if on { format!("Stickers in {name} are hidden now") } else { format!("Stickers in {name} show again") });
                self.save();
            }
            _ => {}
        }
    }

    fn person_name(&mut self, id: &str) -> String {
        if let Some(name) = self.people_names.get(id) {
            return name.clone();
        }
        match self.host.ask(method::PEOPLE_GET, json!({ "person": id }), "person") {
            Some(HostReturn::Ok(person)) if !person.is_null() => {
                person["display_name"].as_str().or(person["name"].as_str()).unwrap_or(id).to_owned()
            }
            _ => format!("User {id}"),
        }
    }

    fn decoration_input(&mut self, id: &str, subject: &str) {
        if id == "show" {
            self.shown_once.insert(subject.to_owned());
            kit::redecorate();
            return;
        }
        if let Some(sticker) = id.strip_prefix("unblock-") {
            self.lists.blocked.retain(|entry| entry.id != sticker);
            self.save();
        } else if let Some(sticker) = id.strip_prefix("always-") {
            let name = self.sticker_name(sticker);
            if !has(&self.lists.allowed, sticker) {
                self.lists.allowed.push(Named { id: sticker.to_owned(), name });
            }
            self.save();
        }
    }
}

impl Decorate for Blocker {
    fn decorate(&mut self, row: DecorateRequest) -> Option<Value> {
        if row.stickers.is_empty() || self.shown_once.contains(&row.message) {
            return None;
        }
        if row.own && self.host.boolean("spare_own") {
            return None;
        }
        let block_all = self.host.boolean("block_all");
        let author = kit::text::person_id(&row.author);
        let server = room_parts(&row.room).map(|(server, _)| server).filter(|server| *server != "@me");
        let hidden: Vec<(String, Why)> = row
            .stickers
            .iter()
            .filter_map(|sticker| {
                let id = discord_id(sticker).unwrap_or(sticker);
                self.lists.hides(block_all, id, author, server).map(|why| (id.to_owned(), why))
            })
            .collect();
        if hidden.is_empty() {
            return None;
        }
        let mut rows = Vec::new();
        if self.host.boolean("picture") {
            // The original's picture (Equicord's blocked.gif, its first
            // frame) 160 px wide with 20 px round corners; the file is 2x
            // for sharp edges, and the cell is its own size, so it starts at
            // the row's start like the button under it.
            let mut picture = ui::image("asset:assets/blocked.png", "sticker blocked");
            picture["width"] = json!(160);
            picture["height"] = json!(188);
            rows.push(ui::row([picture]));
        }
        for (id, why) in &hidden {
            let name = self.sticker_name(id);
            if self.host.boolean("line") {
                let reason = match why {
                    Why::Blocked => "Blocked Sticker",
                    Why::All => "Hidden Sticker (every sticker is)",
                    Why::Person => "Hidden Sticker (from someone whose stickers you hide)",
                    Why::Server => "Hidden Sticker (in a server whose stickers you hide)",
                };
                rows.push(ui::row([ui::text(&format!("{reason}. ID: {id}, NAME: {name}"))]));
            }
            if self.host.boolean("button") {
                // A sticker whose name isn't known yet is "this sticker", not its id.
                let called = if name == format!("Sticker {id}") { "this sticker".to_owned() } else { name.clone() };
                let (button, words) = if *why == Why::Blocked { (format!("unblock-{id}"), format!("Unblock {called}")) } else { (format!("always-{id}"), format!("Always show {called}")) };
                let unblock = if *why == Why::Blocked { ui::danger(&button, &words) } else { ui::secondary(&button, &words) };
                rows.push(ui::row([unblock, ui::secondary("show", "Show once")]));
            }
        }
        Decoration { hide_media: true, tree: (!rows.is_empty()).then(|| ui::tree(rows)), ..Decoration::default() }.into_answer()
    }
}


impl Plugin for Blocker {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        self.lists = self.host.get("lists").unwrap_or_default();
        // Server names for the menus' toasts and the page.
        self.ask(method::SERVERS_LIST, json!({}), "servers");
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            kit::redecorate();
            if self.page_open {
                self.draw_page();
            }
        }
        for (tag, answer) in answers.replies {
            self.reply(&tag, answer);
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if let Event::MessageCreate(envelope) = &event {
            let payload = &envelope.payload;
            for sticker in payload["stickers"].as_array().into_iter().flatten() {
                let id = sticker["id"].as_str().unwrap_or_default().to_owned();
                let name = sticker["name"].as_str().unwrap_or_default().to_owned();
                self.learn(&id, &name);
            }
            let author = &payload["author"];
            if let Some(id) = author["id"].as_str().and_then(discord_id)
                && author["own"] != true
            {
                let name = author["display_name"].as_str().or(author["name"].as_str()).unwrap_or(id).to_owned();
                if self.people_names.len() < NAMES || self.people_names.contains_key(id) {
                    self.people_names.insert(id.to_owned(), name);
                }
            }
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } => self.menu(&action, &target),
            Input::Widget { slot, id, value, .. } if slot == "settings.page" => self.page_input(&id, &value),
            Input::Widget { slot, id, subject, .. } if slot == "message" => self.decoration_input(&id, &subject),
            _ => {}
        }
    }
}

yapfast_plugin!(Blocker);

kit::export!(decorate: Blocker);

#[cfg(test)]
mod tests {
    use super::*;

    fn named(id: &str) -> Named {
        Named { id: id.into(), name: format!("n{id}") }
    }

    #[test]
    fn rules() {
        let mut lists = Lists::default();
        assert_eq!(lists.hides(false, "1", "a", Some("s")), None);
        assert_eq!(lists.hides(true, "1", "a", Some("s")), Some(Why::All));
        lists.blocked.push(named("1"));
        lists.people.push(named("a"));
        lists.servers.push(named("s"));
        assert_eq!(lists.hides(false, "1", "b", None), Some(Why::Blocked));
        assert_eq!(lists.hides(false, "2", "a", None), Some(Why::Person));
        assert_eq!(lists.hides(false, "2", "b", Some("s")), Some(Why::Server));
        assert_eq!(lists.hides(false, "2", "b", Some("t")), None);
        lists.allowed.push(named("2"));
        assert_eq!(lists.hides(true, "2", "a", Some("s")), None);
    }

    #[test]
    fn flipping_from_the_menu() {
        let mut lists = Lists::default();
        assert!(lists.flip_sticker(false, named("1"), "", None));
        assert_eq!(lists.blocked, vec![named("1")]);
        assert!(!lists.flip_sticker(false, named("1"), "", None));
        assert!(lists.blocked.is_empty() && lists.allowed.is_empty());
        // With every sticker hidden, showing one allows it; hiding it again takes that back.
        assert!(!lists.flip_sticker(true, named("2"), "", None));
        assert_eq!(lists.allowed, vec![named("2")]);
        assert!(lists.flip_sticker(true, named("2"), "", None));
        assert!(lists.allowed.is_empty());
        assert!(lists.toggle("people", named("p")) && !lists.toggle("people", named("p")));
    }

    #[test]
    fn labels_are_unique() {
        let entries = vec![Named { id: "1111".into(), name: "a".into() }, Named { id: "2222".into(), name: "a".into() }, Named { id: "3".into(), name: "b".into() }];
        assert_eq!(labels(&entries), vec!["a · 1111", "a · 2222", "b"]);
    }

    #[test]
    fn long_lists_are_searched() {
        let many: Vec<Named> = (0..100).map(|n| Named { id: n.to_string(), name: format!("Server {n}") }).collect();
        let (shown, more) = narrowed(&many, "");
        assert_eq!((shown.len(), more), (64, 36));
        let (shown, more) = narrowed(&many, "server 9");
        assert_eq!((shown.len(), more), (11, 0));
    }
}
