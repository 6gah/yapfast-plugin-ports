//! Whitelisted Emojis: the `:` emoji suggestions hold only the emoji allowed.
//!
//! Re-implemented from the behaviour of Equicord's WhitelistedEmojis
//! (GPL-3.0); no code of it is used. The original filters the autocomplete's
//! results: custom emoji (Server Emojis) and default ones (Default Emojis)
//! that aren't on its list. Here Server Emojis sets `ui.picker_options`
//! `suggest: unicode` (no server's emoji in the suggestions) and offers the
//! allowed custom emoji as the plugin's own suggestions
//! (`ui.set_suggestions`). The list is the plugin's own, picked on its page
//! from the servers' emoji and a set of Unicode ones, or from a reaction's
//! and a server's menu.

pub mod emoji;

use std::collections::{BTreeMap, HashSet};

use emoji::{Found, base, scan, unicode_in};
use kit::picker::{PickerOptions, Suggest, Suggestion};
use kit::text::discord_id;
use kit::{Host, ui};
use serde::{Deserialize, Serialize};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{self, Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// The Unicode emoji the page offers with one click.
const COMMON: [&str; 32] = [
    "😂", "😭", "❤️", "👍", "👎", "🙏", "😊", "😍", "🥺", "😅", "🤣", "😎", "😢", "😡", "🔥", "✨",
    "💀", "👀", "🎉", "💯", "✅", "❌", "👋", "🤔", "😳", "🙄", "😴", "🥰", "😘", "💖", "🫡", "🤷",
];
/// Allowed emoji drawn on the page, so a long list stays inside the 256
/// cells a page takes.
const SHOWN: usize = 80;
/// The most options a drop-down takes.
const OPTIONS: usize = 64;
/// After an emoji's name in the picker, when it is allowed already.
const ALLOWED_MARK: &str = " \u{b7} allowed";
/// The most pictures kept for the pickers.
const PICTURES: usize = 4000;

/// One allowed emoji: a custom one by `id`, or a Unicode one by `text`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Allowed {
    pub id: String,
    pub name: String,
    pub text: String,
    pub server: String,
    pub server_name: String,
    /// A custom emoji that moves, which Discord writes `<a:name:id>`.
    pub animated: bool,
}

impl Allowed {
    pub fn custom(id: &str, name: &str, server: &str, server_name: &str) -> Self {
        Allowed { id: id.to_owned(), name: name.to_owned(), server: server.to_owned(), server_name: server_name.to_owned(), ..Allowed::default() }
    }

    pub fn unicode(text: &str) -> Self {
        Allowed { text: text.to_owned(), ..Allowed::default() }
    }

    fn same(&self, other: &Allowed) -> bool {
        if self.id.is_empty() && other.id.is_empty() {
            base(&self.text) == base(&other.text)
        } else {
            self.id == other.id
        }
    }
}

/// The suggestions the plugin offers for the custom emoji on the list: each
/// as Discord writes it. Names Yapfast takes are 2 to 32 letters, digits, `_`,
/// `-` or `+`; shorter ones are left out.
pub fn suggested(list: &[Allowed]) -> Vec<Suggestion> {
    let mut out: Vec<Suggestion> = Vec::new();
    for entry in list.iter().filter(|entry| !entry.id.is_empty()) {
        let insert = format!("<{}:{}:{}>", if entry.animated { "a" } else { "" }, entry.name, entry.id);
        let suggestion = Suggestion::new(&entry.name, &insert).detail(&entry.server_name);
        if suggestion.usable() && !out.iter().any(|known| known.insert == suggestion.insert) {
            out.push(suggestion);
        }
    }
    out
}

/// An emoji as a menu or a reaction names it: `name:id`, `<:name:id>` or the character.
pub fn reaction(key: &str) -> Option<Allowed> {
    let key = key.trim();
    if let Some(Found::Custom { id, name }) = scan(key).into_iter().next() {
        let animated = key.starts_with("<a:");
        return Some(Allowed { animated, ..Allowed::custom(&id, &name, "", "") });
    }
    if let Some((name, id)) = key.trim_start_matches("a:").rsplit_once(':')
        && !id.is_empty()
        && id.bytes().all(|b| b.is_ascii_digit())
    {
        return Some(Allowed { animated: key.starts_with("a:"), ..Allowed::custom(id, name, "", "") });
    }
    unicode_in(key).into_iter().next().map(|text| Allowed::unicode(&text))
}

/// A list read back from a file: this plugin's export, or the original's
/// (`{ "emojis": [{ id, name, guildId?, surrogates? }] }`).
pub fn import(text: &str) -> Result<Vec<Allowed>, String> {
    let value: Value = json::from_str(text).map_err(|error| format!("it isn't JSON: {error}"))?;
    let items = value["emojis"].as_array().ok_or("it has no `emojis` list")?;
    let mut out: Vec<Allowed> = Vec::new();
    for item in items {
        let surrogates = item["surrogates"].as_str().or(item["text"].as_str()).unwrap_or_default();
        let id = item["id"].as_str().unwrap_or_default();
        let entry = if !surrogates.is_empty() {
            Allowed { name: item["name"].as_str().unwrap_or_default().to_owned(), ..Allowed::unicode(surrogates) }
        } else if !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()) {
            Allowed {
                animated: item["animated"].as_bool().unwrap_or(false),
                ..Allowed::custom(
                    id,
                    item["name"].as_str().unwrap_or("emoji"),
                    item["guildId"].as_str().or(item["server"].as_str()).unwrap_or_default(),
                    item["guildName"].as_str().unwrap_or_default(),
                )
            }
        } else {
            continue;
        };
        if !out.iter().any(|known| known.same(&entry)) {
            out.push(entry);
        }
    }
    Ok(out)
}

/// The list as a file, in the original's shape so either can read it.
pub fn export(list: &[Allowed]) -> String {
    let emojis: Vec<Value> = list
        .iter()
        .map(|entry| {
            if entry.id.is_empty() {
                json!({ "type": "emoji", "id": "", "name": entry.name, "surrogates": entry.text })
            } else {
                json!({ "type": "emoji", "id": entry.id, "name": entry.name, "guildId": entry.server, "guildName": entry.server_name, "animated": entry.animated })
            }
        })
        .collect();
    json::to_string_pretty(&json!({ "emojis": emojis })).unwrap_or_default()
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Named {
    pub id: String,
    pub name: String,
}

/// Servers named by their channels, for a Yapfast without `servers.list`.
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

#[derive(Default)]
struct Whitelist {
    host: Host,
    list: Vec<Allowed>,
    servers: Vec<Named>,
    /// Each server's emoji as `(id, name)`, once read.
    emojis: BTreeMap<String, Vec<(String, String)>>,
    /// The ids of the custom emoji seen that move.
    moving: HashSet<String>,
    chosen: BTreeMap<String, String>,
    /// What each picker's search holds.
    finding: BTreeMap<String, String>,
    typed: String,
    /// Pictures for the pickers, by id: servers' icons and emoji's own.
    pictures: BTreeMap<String, String>,
    page_open: bool,
    /// An imported file's body as it is read, piece by piece.
    reading: Option<(u64, Vec<u8>)>,
}

impl Whitelist {
    /// What the `:` suggestions do: with Server Emojis on, no server's emoji
    /// (Unicode's alone), and the allowed custom ones as the plugin's own.
    /// A refused call is quiet: the suggestions stay as Yapfast has them.
    fn apply(&self) {
        if self.host.boolean("custom") {
            PickerOptions::new().suggest(Suggest::Unicode).send();
            kit::picker::suggestions(suggested(&self.list)).done();
        } else {
            PickerOptions::new().send();
            kit::picker::suggestions([]).done();
        }
    }

    fn toast(&self, text: &str) {
        if !self.host.boolean("disable_toasts") {
            ui::toast(text);
        }
    }

    fn save(&mut self) {
        let list = self.list.clone();
        self.host.put("list", &list);
        self.apply();
        if self.page_open {
            self.draw_page();
        }
    }

    fn add_many(&mut self, entries: Vec<Allowed>) -> usize {
        let mut added = 0;
        for entry in entries {
            if !self.list.iter().any(|known| known.same(&entry)) {
                self.list.push(entry);
                added += 1;
            }
        }
        added
    }

    /// An older version's Show Toasts, turned off, becomes Disable Toasts on,
    /// once (the original's switch is the other way round).
    fn migrate_toasts(&mut self) {
        kit::settings::migrate(&mut self.host, "toasts", "disable_toasts", |old| old.as_bool().map(|show| Value::Bool(!show)));
    }

    fn ask(&mut self, method: &str, payload: Value, tag: &str) {
        if let Some(answer) = self.host.ask(method, payload, tag) {
            self.reply(tag, answer);
        }
    }

    fn server_name(&self, id: &str) -> String {
        self.servers.iter().find(|server| server.id == id).map(|server| server.name.clone()).unwrap_or_else(|| format!("Server {id}"))
    }

    fn details(&mut self, server: &str, tag: &str) {
        self.ask(method::SERVERS_DETAILS, json!({ "server": server }), &format!("{tag}:{server}"));
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        if tag == "servers" && matches!(answer, HostReturn::Unsupported) {
            self.ask(method::ROOMS_LIST, json!({ "limit": 400 }), "rooms");
            return;
        }
        if tag == "opened" || tag == "read" {
            self.import_reply(tag, answer);
            return;
        }
        if tag == "saved" {
            match answer {
                HostReturn::Ok(value) if value["saved"] == true => self.toast("Successfully exported emojis"),
                HostReturn::Ok(_) => {}
                HostReturn::Denied { reason } | HostReturn::Error { message: reason } => ui::toast(&format!("Couldn't export: {reason}")),
                _ => ui::toast("Couldn't export: this Yapfast can't save files"),
            }
            return;
        }
        let value = match answer {
            HostReturn::Ok(value) => value,
            HostReturn::Denied { reason } | HostReturn::Error { message: reason } => {
                if tag.starts_with("allow:") {
                    ui::toast(&format!("Couldn't read that server's emoji: {reason}"));
                }
                return;
            }
            _ => return,
        };
        match tag {
            "servers" => {
                self.servers = value
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|server| Some(Named { id: server["id"].as_str()?.to_owned(), name: server["name"].as_str().unwrap_or("Server").to_owned() }))
                    .collect();
                self.servers.sort_by_key(|server| server.name.to_lowercase());
                for server in value.as_array().into_iter().flatten() {
                    self.keep_picture(server["id"].as_str(), server["icon"].as_str());
                }
            }
            "rooms" => self.servers = servers_of_rooms(value.as_array().map(Vec::as_slice).unwrap_or_default()),
            _ => {
                let Some((kind, server)) = tag.split_once(':') else { return };
                let list: Vec<(String, String)> = value["emojis"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|emoji| Some((emoji["id"].as_str()?.to_owned(), emoji["name"].as_str().unwrap_or("emoji").to_owned())))
                    .collect();
                self.emojis.insert(server.to_owned(), list.clone());
                for emoji in value["emojis"].as_array().into_iter().flatten() {
                    if let (Some(id), Some(true)) = (emoji["id"].as_str(), emoji["animated"].as_bool()) {
                        self.moving.insert(id.to_owned());
                    }
                }
                for emoji in value["emojis"].as_array().into_iter().flatten() {
                    self.keep_picture(emoji["id"].as_str(), emoji["url"].as_str());
                }
                let server_name = self.server_name(server);
                match kind {
                    "allow" => {
                        let added = self.add_many(list.iter().map(|(id, name)| Allowed { animated: self.moving.contains(id), ..Allowed::custom(id, name, server, &server_name) }).collect());
                        self.toast(&format!("Added {added} emojis to the list, {} already in the list", list.len() - added));
                        self.save();
                        return;
                    }
                    "remove" => {
                        let before = self.list.len();
                        let ids: HashSet<&String> = list.iter().map(|(id, _)| id).collect();
                        self.list.retain(|entry| entry.server != server && !ids.contains(&entry.id));
                        self.toast(&format!("Removed {} emojis from the list", before - self.list.len()));
                        self.save();
                        return;
                    }
                    _ => {}
                }
            }
        }
        if self.page_open {
            self.draw_page();
        }
    }

    fn import_reply(&mut self, tag: &str, answer: HostReturn) {
        let value = match answer {
            HostReturn::Ok(value) => value,
            HostReturn::Unsupported => {
                ui::toast("Couldn't import: this Yapfast can't open files for plugins yet");
                self.reading = None;
                return;
            }
            HostReturn::Denied { reason } | HostReturn::Error { message: reason } => {
                ui::toast(&format!("Couldn't import: {reason}"));
                self.reading = None;
                return;
            }
            HostReturn::Pending { .. } => return,
        };
        if tag == "opened" {
            if value["opened"] != true {
                return;
            }
            let Some(body) = value["body"].as_u64() else { return };
            self.reading = Some((body, Vec::new()));
            self.read_more();
            return;
        }
        let Some((body, mut bytes)) = self.reading.take() else { return };
        let piece = value["data_base64"].as_str().and_then(yapfast_pdk::wire::base64::decode).unwrap_or_default();
        bytes.extend_from_slice(&piece);
        if value["eof"] == true || piece.is_empty() {
            kit::post(method::HTTP_RELEASE, json!({ "body": body }));
            match import(&String::from_utf8_lossy(&bytes)) {
                Ok(list) => {
                    self.list = list;
                    self.toast("Successfully imported emojis");
                    self.save();
                }
                Err(why) => ui::toast(&format!("Failed to import emojis: {why}")),
            }
            return;
        }
        self.reading = Some((body, bytes));
        self.read_more();
    }

    fn read_more(&mut self) {
        let Some((body, bytes)) = &self.reading else { return };
        let payload = json!({ "body": body, "offset": bytes.len(), "length": 512 * 1024 });
        self.ask(method::HTTP_READ, payload, "read");
    }

    fn open_page(&mut self) {
        self.page_open = true;
        self.ask(method::SERVERS_LIST, json!({}), "servers");
        self.draw_page();
    }

    /// The servers the picker offers under its search, a drop-down's worth,
    /// and how many more match.
    fn offered_servers(&self) -> (Vec<Named>, usize) {
        let find = self.finding.get("server").map(|find| find.trim().to_lowercase()).unwrap_or_default();
        let matching: Vec<Named> = self.servers.iter().filter(|server| find.is_empty() || server.name.to_lowercase().contains(&find)).cloned().collect();
        let more = matching.len().saturating_sub(OPTIONS);
        (matching.into_iter().take(OPTIONS).collect(), more)
    }

    /// A server's emoji under the emoji search, a drop-down's worth, and how
    /// many more match.
    fn offered_emojis(&self, server: &str) -> (Vec<(String, String)>, usize) {
        let find = self.finding.get("emoji").map(|find| find.trim().trim_matches(':').to_lowercase()).unwrap_or_default();
        let matching: Vec<(String, String)> = self.emojis.get(server).into_iter().flatten().filter(|(_, name)| find.is_empty() || name.to_lowercase().contains(&find)).cloned().collect();
        let more = matching.len().saturating_sub(OPTIONS);
        (matching.into_iter().take(OPTIONS).collect(), more)
    }

    /// A search field over a picker with more than a drop-down takes, or one
    /// already searched.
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

    /// The server the custom picker shows, its emoji asked for once.
    fn picked_server(&mut self) -> Option<Named> {
        let label = self.chosen.get("server").cloned();
        let (servers, _) = self.offered_servers();
        let server = label.and_then(|label| servers.iter().find(|server| server.name == label).cloned()).or_else(|| servers.first().cloned())?;
        if !self.emojis.contains_key(&server.id) {
            self.emojis.insert(server.id.clone(), Vec::new());
            self.details(&server.id, "emojis");
        }
        Some(server)
    }

    /// Keeps an `https://` picture for `id`, at most `PICTURES` of them.
    fn keep_picture(&mut self, id: Option<&str>, picture: Option<&str>) {
        let (Some(id), Some(picture)) = (id, picture) else { return };
        if picture.starts_with("https://") && (self.pictures.len() < PICTURES || self.pictures.contains_key(id)) {
            self.pictures.insert(id.to_owned(), picture.to_owned());
        }
    }

    fn picture(&self, id: &str) -> String {
        self.pictures.get(id).cloned().unwrap_or_default()
    }

    /// A group's header as the original's: its name, and a small Remove all
    /// at the end.
    fn group_head(name: &str, id: &str) -> Value {
        ui::row([ui::heading(name), ui::at_end(ui::small(ui::secondary(id, "Remove all")))])
    }

    /// One whitelisted emoji as the original's item: its picture (a custom
    /// one's) and name, and Remove at the row's end.
    fn emoji_item(&self, index: usize, entry: &Allowed) -> Value {
        let (picture, name) = if entry.id.is_empty() {
            (String::new(), entry.text.clone())
        } else {
            // The original's 64 px emoji picture, from the server's answer or Discord's CDN.
            let known = self.picture(&entry.id);
            let picture = if known.is_empty() { format!("{}?size=64", yapfast_pdk::discord::emoji_url(&entry.id, false)) } else { known };
            (picture, entry.name.clone())
        };
        ui::list_row(&picture, &name, "", false, [ui::ghost(&format!("rm.{index}"), "Remove")])
    }

    fn draw_page(&mut self) {
        // The original's three switches, its list, Export, Import and Reset;
        // then the port's own switches and pickers.
        let mut rows = vec![ui::row([ui::settings_form(&["unicode", "custom", "disable_toasts"])])];

        // The list: Default Emojis (Unicode, and custom ones of no known
        // server), then a group per server.
        let mut shown = 0;
        let defaults: Vec<(usize, &Allowed)> = self.list.iter().enumerate().filter(|(_, entry)| entry.server.is_empty()).collect();
        let mut groups: BTreeMap<String, Vec<(usize, &Allowed)>> = BTreeMap::new();
        for (index, entry) in self.list.iter().enumerate().filter(|(_, entry)| !entry.server.is_empty()) {
            groups.entry(entry.server.clone()).or_default().push((index, entry));
        }
        let mut sections: Vec<(String, String, Vec<(usize, &Allowed)>)> = Vec::new();
        if !defaults.is_empty() {
            sections.push(("Default emojis".to_owned(), "rmgroup.default".to_owned(), defaults));
        }
        for (group, (server, entries)) in groups.into_iter().enumerate() {
            let name = entries.iter().find(|(_, entry)| !entry.server_name.is_empty()).map(|(_, entry)| entry.server_name.clone()).unwrap_or_else(|| self.server_name(&server));
            sections.push((format!("{name} emojis"), format!("rmgroup.{group}"), entries));
        }
        for (name, remove_all, entries) in sections {
            let room = SHOWN.saturating_sub(shown);
            let cells: Vec<Value> = entries.iter().take(room).map(|(index, entry)| self.emoji_item(*index, entry)).collect();
            shown += cells.len();
            rows.push(Self::group_head(&name, &remove_all));
            rows.extend(cells.into_iter().map(|cell| ui::row([cell])));
            if entries.len() > room {
                rows.push(ui::row([ui::muted(&format!("{} more", entries.len() - room))]));
            }
        }
        if self.list.is_empty() {
            rows.push(ui::row([ui::empty_state("image", "No emojis in the whitelist", "Add them below, or from a reaction's or a server's menu.")]));
        }
        rows.push(ui::end_buttons([
            ui::secondary("export", "Export emojis"),
            ui::secondary("import", "Import emojis"),
            ui::secondary("reset", "Reset emojis"),
        ]));

        // Custom emoji from a server.
        let mut custom = Vec::new();
        let (servers, more_servers) = self.offered_servers();
        custom.extend(self.search_rows("server", more_servers, "a server"));
        match self.picked_server() {
            None if self.servers.is_empty() => custom.push(ui::row([ui::muted("Your servers load here. You can also right-click a server for Add all guild emojis, or a reaction to add or remove it.")])),
            None => custom.push(ui::row([ui::muted("No server matches the search.")])),
            Some(server) => {
                let options: Vec<(String, String)> = servers.iter().map(|server| (server.name.clone(), self.picture(&server.id))).collect();
                custom.push(ui::row([ui::setting("Server", "", ui::picker_with_icons("pick.server", "", &options, &server.name))]));
                let (emojis, more_emoji) = self.offered_emojis(&server.id);
                custom.extend(self.search_rows("emoji", more_emoji, "an emoji"));
                if emojis.is_empty() {
                    let searched = self.finding.get("emoji").is_some_and(|find| !find.trim().is_empty());
                    custom.push(ui::row([ui::muted(if searched { "No emoji matches the search." } else { "No custom emoji in this server, or they are still loading." })]));
                } else {
                    let options: Vec<(String, String)> = emojis.iter().map(|(id, name)| {
                        let mark = if self.list.iter().any(|entry| entry.id == *id) { ALLOWED_MARK } else { "" };
                        (format!(":{name}:{mark}"), self.picture(id))
                    }).collect();
                    let chosen = self.chosen.get("emoji").filter(|label| options.iter().any(|(name, _)| name == *label)).cloned().unwrap_or_else(|| options[0].0.clone());
                    custom.push(ui::row([ui::setting_with("Emoji", "", [
                        ui::picker_with_icons("pick.emoji", "", &options, &chosen),
                        ui::small(ui::secondary("add.emoji", "Add")),
                    ])]));
                }
                custom.push(ui::row([ui::setting_with("All guild emojis", "", [
                    ui::small(ui::secondary("remove.server", "Remove all")),
                    ui::small(ui::secondary("add.server", "Add all")),
                ])]));
            }
        }
        rows.extend(ui::group("Add custom emojis", custom));

        // Unicode emoji: the common ones not in the list yet, or any typed in.
        let picks: Vec<Value> = COMMON
            .iter()
            .enumerate()
            .filter(|(_, text)| !self.list.iter().any(|entry| entry.id.is_empty() && base(&entry.text) == base(text)))
            .map(|(index, text)| ui::tip(ui::small(ui::ghost(&format!("common.{index}"), text)), "Add to Whitelist"))
            .collect();
        let mut unicode_rows = Vec::new();
        if !picks.is_empty() {
            unicode_rows.push(ui::row([ui::grid(8, picks)]));
        }
        unicode_rows.push(ui::row([ui::input("typed", "Type or paste emoji", &self.typed), ui::small(ui::secondary("add.typed", "Add these"))]));
        rows.extend(ui::group("Add Unicode emojis", unicode_rows));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    /// The original's "Are you sure?" alert before Import and Reset.
    fn confirm(&self, body: &str, yes: (&str, &str)) {
        ui::dialog(ui::tree([
            ui::row([ui::title("Are you sure?")]),
            ui::row([ui::text(body)]),
            ui::dialog_buttons(Some(("confirm.cancel", "Cancel")), yes, "danger"),
        ]));
    }

    fn page_input(&mut self, id: &str, value: &str) {
        match id {
            "#opened" => return self.open_page(),
            "find.server" | "find.emoji" => {
                self.finding.insert(id.trim_start_matches("find.").to_owned(), value.to_owned());
            }
            "pick.server" => {
                self.chosen.insert("server".into(), value.to_owned());
                self.chosen.remove("emoji");
            }
            "pick.emoji" => {
                self.chosen.insert("emoji".into(), value.to_owned());
                return;
            }
            "typed" => {
                self.typed = value.to_owned();
                return;
            }
            "add.emoji" => {
                let Some(server) = self.picked_server() else { return };
                let (emojis, _) = self.offered_emojis(&server.id);
                let chosen = self.chosen.get("emoji").map(|label| label.trim_end_matches(ALLOWED_MARK).trim_matches(':').to_owned());
                let found = chosen.and_then(|name| emojis.iter().find(|(_, n)| *n == name).cloned()).or_else(|| emojis.first().cloned());
                let Some((emoji, name)) = found else { return };
                if self.add_many(vec![Allowed { animated: self.moving.contains(&emoji), ..Allowed::custom(&emoji, &name, &server.id, &server.name) }]) > 0 {
                    self.toast(&format!("Added \":{name}:\" to the list"));
                } else {
                    self.toast(&format!("\":{name}:\" is already in the list"));
                }
                return self.save();
            }
            "add.server" | "remove.server" => {
                let Some(server) = self.picked_server() else { return };
                let kind = if id == "add.server" { "allow" } else { "remove" };
                return self.details(&server.id, kind);
            }
            "add.typed" => {
                let found = unicode_in(&self.typed);
                if found.is_empty() {
                    ui::toast("Couldn't allow them: there's no emoji in what you typed");
                    return;
                }
                let added = self.add_many(found.iter().map(|text| Allowed::unicode(text)).collect());
                self.toast(&format!("Added {added} emojis to the list, {} already in the list", found.len() - added));
                self.typed.clear();
                return self.save();
            }
            "export" => {
                let text = export(&self.list);
                if let Some(answer) = self.host.ask(method::FILES_SAVE, json!({ "name": "whitelisted-emojis.json", "text": text }), "saved") {
                    self.reply("saved", answer);
                }
                return;
            }
            "import" => return self.confirm("This will overwrite your current whitelist.", ("import.yes", "Import")),
            "reset" => return self.confirm("This will remove all emojis from your whitelist.", ("reset.yes", "Reset")),
            "confirm.cancel" => return ui::clear_slot("dialog"),
            "import.yes" => {
                ui::clear_slot("dialog");
                self.ask(method::FILES_OPEN, json!({ "title": "Import Emojis", "extensions": ["json"] }), "opened");
                return;
            }
            "reset.yes" => {
                ui::clear_slot("dialog");
                self.list.clear();
                self.toast("Reset emojis");
                return self.save();
            }
            _ => {
                if let Some(index) = id.strip_prefix("rm.").and_then(|n| n.parse::<usize>().ok()) {
                    if index < self.list.len() {
                        let gone = self.list.remove(index);
                        self.toast(&format!("Removed \"{}\" from the list", if gone.id.is_empty() { gone.text } else { format!(":{}:", gone.name) }));
                    }
                    return self.save();
                }
                if let Some(group) = id.strip_prefix("rmgroup.") {
                    let before = self.list.len();
                    if group == "default" {
                        self.list.retain(|entry| !entry.server.is_empty());
                    } else if let Ok(group) = group.parse::<usize>() {
                        let mut servers: Vec<String> = self.list.iter().filter(|entry| !entry.server.is_empty()).map(|entry| entry.server.clone()).collect();
                        servers.sort();
                        servers.dedup();
                        if let Some(server) = servers.get(group).cloned() {
                            self.list.retain(|entry| entry.server != server);
                        }
                    }
                    self.toast(&format!("Removed {} emojis from the list", before - self.list.len()));
                    return self.save();
                }
                if let Some(index) = id.strip_prefix("common.").and_then(|n| n.parse::<usize>().ok()) {
                    let Some(text) = COMMON.get(index) else { return };
                    let entry = Allowed::unicode(text);
                    if let Some(at) = self.list.iter().position(|known| known.same(&entry)) {
                        self.list.remove(at);
                    } else {
                        self.list.push(entry);
                    }
                    return self.save();
                }
                return;
            }
        }
        self.draw_page();
    }

    fn menu(&mut self, action: &str, target: &str) {
        match action {
            "emoji" => {
                let Some(mut entry) = reaction(target) else {
                    ui::toast("Couldn't read that emoji");
                    return;
                };
                entry.animated |= self.moving.contains(&entry.id);
                let label = if entry.id.is_empty() { entry.text.clone() } else { format!(":{}:", entry.name) };
                if let Some(at) = self.list.iter().position(|known| known.same(&entry)) {
                    self.list.remove(at);
                    self.toast(&format!("Removed \"{label}\" from the list"));
                } else {
                    self.list.push(entry);
                    self.toast(&format!("Added \"{label}\" to the list"));
                }
                self.save();
            }
            "allow-server" => {
                let server = discord_id(target).unwrap_or(target).to_owned();
                self.details(&server, "allow");
            }
            "remove-server" => {
                let server = discord_id(target).unwrap_or(target).to_owned();
                self.details(&server, "remove");
            }
            _ => {}
        }
    }
}

impl Plugin for Whitelist {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        self.list = self.host.get("list").unwrap_or_default();
        self.migrate_toasts();
        self.apply();
        self.ask(method::SERVERS_LIST, json!({}), "servers");
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            self.apply();
            if self.page_open {
                self.draw_page();
            }
        }
        for (tag, answer) in answers.replies {
            self.reply(&tag, answer);
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } => self.menu(&action, &target),
            Input::Widget { slot, id, value, .. } if slot == "settings.page" => self.page_input(&id, &value),
            Input::Widget { slot, id, value, .. } if slot == "dialog" && matches!(id.as_str(), "confirm.cancel" | "import.yes" | "reset.yes") => self.page_input(&id, &value),
            _ => {}
        }
    }
}

yapfast_plugin!(Whitelist);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_allowed_custom_emoji_are_suggested_as_discord_writes_them() {
        let moving = Allowed { animated: true, ..Allowed::custom("2", "party", "s", "Cats") };
        let list = vec![Allowed::custom("1", "kekw", "s", "Cats"), moving, Allowed::unicode("❤️"), Allowed::custom("3", "x", "s", "Cats")];
        let items = suggested(&list);
        let writes: Vec<&str> = items.iter().map(|item| item.insert.as_str()).collect();
        assert_eq!(writes, ["<:kekw:1>", "<a:party:2>"], "Unicode is Yapfast's own, a one-letter name isn't offered");
        assert_eq!(items[0].detail, "Cats");
    }

    #[test]
    fn reactions_and_files() {
        assert_eq!(reaction("<:kekw:123>"), Some(Allowed::custom("123", "kekw", "", "")));
        assert!(reaction("<a:party:7>").unwrap().animated);
        assert_eq!(reaction("kekw:123"), Some(Allowed::custom("123", "kekw", "", "")));
        assert_eq!(reaction("👍"), Some(Allowed::unicode("👍")));
        assert_eq!(reaction("hello"), None);
        let list = vec![Allowed::custom("1", "kekw", "5", "Cats"), Allowed { name: "heart".into(), ..Allowed::unicode("❤️") }];
        assert_eq!(import(&export(&list)).unwrap(), list);
        let original = r#"{"emojis":[{"type":"emoji","id":"","name":"thumbsup","surrogates":"👍"},{"type":"emoji","id":"77","name":"pog","guildId":"9","url":"x"},{"type":"emoji","id":"77","name":"pog"}]}"#;
        let read = import(original).unwrap();
        assert_eq!(read.len(), 2);
        assert_eq!(read[1].server, "9");
        assert!(import("[]").is_err());
    }
}
