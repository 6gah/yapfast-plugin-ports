//! The Keywords editor on the plugin's own page, as the original's
//! KeywordEntries: one entry per keyword, each with its pattern, Ignore Case,
//! Ignore Bots, a Whitelist and a Blacklist of people, channels and servers
//! picked by name (with avatars and icons, never typed ids) and its List
//! priority. Kept in storage under `entries`.
//!
//! One entry is open at a time (the others are one row each, a click opens
//! one), so a long list stays inside a page's 256 rows and cells.

use std::collections::HashMap;

use kit::{Host, ui};
use serde::{Deserialize, Serialize};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::wire::method;

/// The most entries, as the old manifest list held.
pub const MOST: usize = 100;
/// The most options a drop-down takes.
const OPTIONS: usize = 64;

/// One person, channel or server on a list.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Named {
    /// A person's or server's Discord id, or a channel's own id.
    pub id: String,
    #[serde(default)]
    pub name: String,
    /// `person`, `channel` or `server`; empty for an id typed in an older version.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub icon: String,
}

/// One keyword entry, the original's fields.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    pub find: String,
    pub ignore_case: bool,
    pub ignore_bots: bool,
    pub whitelist: Vec<Named>,
    pub blacklist: Vec<Named>,
    /// List priority (Advanced): the whitelist wins when a message is on both.
    pub whitelist_first: bool,
}

impl Default for Entry {
    fn default() -> Self {
        Entry { find: String::new(), ignore_case: false, ignore_bots: true, whitelist: Vec::new(), blacklist: Vec::new(), whitelist_first: false }
    }
}

/// An id as the lists compare it: a Discord id's digits, however Yapfast wrote it.
pub fn plain(id: &str) -> String {
    kit::text::discord_id(id).unwrap_or(id).to_owned()
}

/// The old manifest list's rows (typed ids) as entries.
pub fn from_rows(rows: &Value) -> Option<Vec<Entry>> {
    let named = |text: &str| -> Vec<Named> {
        kit::settings::ids_in(text).into_iter().map(|id| Named { name: id.clone(), id, ..Named::default() }).collect()
    };
    let entries = rows
        .as_array()?
        .iter()
        .map(|row| Entry {
            find: row["find"].as_str().unwrap_or_default().to_owned(),
            ignore_case: row["ignore_case"] == true,
            ignore_bots: row["bots"] != false,
            whitelist: named(row["only_in"].as_str().unwrap_or_default()),
            blacklist: named(row["never_in"].as_str().unwrap_or_default()),
            whitelist_first: row["priority"] == "whitelist",
        })
        .collect();
    Some(entries)
}

/// What the pickers offer: you, your friends, the open conversation's
/// members, the people seen, the sidebar's channels and your servers.
#[derive(Debug, Default)]
pub struct Editor {
    pub entries: Vec<Entry>,
    /// The entry drawn open.
    pub open: Option<usize>,
    people: Vec<Named>,
    rooms: Vec<Value>,
    servers: Vec<Named>,
    candidates: Vec<Named>,
    /// Each list's search and pick, by `<entry>.<list>`.
    finding: HashMap<String, String>,
    choosing: HashMap<String, String>,
}

/// What an input did.
#[derive(Debug, PartialEq, Eq)]
pub enum Edit {
    /// Not the editor's.
    None,
    /// Only drawn again (a search, a pick, an entry opened).
    Redraw,
    /// Typed: stored, not drawn again under the caret.
    Typed,
    /// Changed: stored and drawn again.
    Changed,
}

const TAGS: [&str; 5] = ["kn.me", "kn.friends", "kn.members", "kn.rooms", "kn.servers"];

impl Editor {
    pub fn load(&mut self, host: &Host) {
        self.entries = host.get("entries").unwrap_or_default();
    }

    pub fn save(&self, host: &mut Host) {
        host.put("entries", &self.entries);
    }

    /// Asks for the candidates; late answers go to [`Editor::answered`].
    pub fn refresh(&mut self, host: &mut Host) {
        let calls = [
            (method::ACCOUNT_ME, json!({}), TAGS[0]),
            (method::PEOPLE_FRIENDS, json!({}), TAGS[1]),
            (method::PEOPLE_MEMBERS, json!({}), TAGS[2]),
            (method::ROOMS_LIST, json!({ "limit": 400 }), TAGS[3]),
            (method::SERVERS_LIST, json!({}), TAGS[4]),
        ];
        for (call, payload, tag) in calls {
            if let Some(answer) = host.ask(call, payload, tag) {
                self.take(tag, &answer);
            }
        }
        self.build();
    }

    /// A late answer: whether it was the editor's (then only drawn again).
    pub fn answered(&mut self, tag: &str, answer: &HostReturn) -> bool {
        if !TAGS.contains(&tag) {
            return false;
        }
        self.take(tag, answer);
        self.build();
        true
    }

    fn take(&mut self, tag: &str, answer: &HostReturn) {
        let HostReturn::Ok(value) = answer else { return };
        let person = |item: &Value| -> Option<Named> {
            let id = plain(item["id"].as_str()?);
            let name = item["display_name"].as_str().or(item["name"].as_str()).unwrap_or(&id).to_owned();
            let icon = item["avatar"].as_str().filter(|a| a.starts_with("https://")).unwrap_or_default().to_owned();
            Some(Named { id, name, kind: "person".into(), icon })
        };
        match tag {
            "kn.me" => {
                if let Some(me) = person(value) {
                    self.seen_person(me);
                }
            }
            "kn.friends" | "kn.members" => {
                let items = value.as_array().cloned().or_else(|| value["members"].as_array().cloned()).unwrap_or_default();
                for item in items {
                    if let Some(found) = person(&item).or_else(|| person(&item["person"])) {
                        self.seen_person(found);
                    }
                }
            }
            "kn.rooms" => self.rooms = value.as_array().cloned().unwrap_or_default(),
            "kn.servers" => {
                self.servers = value
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|server| {
                        Some(Named {
                            id: server["id"].as_str()?.to_owned(),
                            name: server["name"].as_str()?.to_owned(),
                            kind: "server".into(),
                            icon: server["icon"].as_str().filter(|i| i.starts_with("https://")).unwrap_or_default().to_owned(),
                        })
                    })
                    .collect();
            }
            _ => {}
        }
    }

    /// Someone who wrote while the plugin ran, offered from now on.
    pub fn seen(&mut self, id: &str, name: &str, avatar: &str) {
        let avatar = if avatar.starts_with("https://") { avatar } else { "" };
        if self.seen_person(Named { id: plain(id), name: name.to_owned(), kind: "person".into(), icon: avatar.to_owned() }) {
            self.build();
        }
    }

    fn seen_person(&mut self, person: Named) -> bool {
        if person.id.is_empty() || self.people.iter().any(|known| known.id == person.id) {
            return false;
        }
        if self.people.len() >= 500 {
            self.people.remove(0);
        }
        self.people.push(person);
        true
    }

    fn build(&mut self) {
        let server_name = |id: &str| self.servers.iter().find(|server| server.id == id).map(|server| server.name.clone());
        let mut candidates: Vec<Named> = self.people.clone();
        candidates.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        for room in &self.rooms {
            if room["dm"] == true {
                continue;
            }
            let (Some(id), Some(server)) = (room["id"].as_str(), room["server"].as_str()) else { continue };
            let channel = kit::text::room_parts(id).map(|(_, channel)| channel).unwrap_or(id);
            let name = room["name"].as_str().unwrap_or(channel);
            let label = match server_name(server) {
                Some(server) => format!("#{name} \u{b7} {server}"),
                None => format!("#{name}"),
            };
            let icon = self.servers.iter().find(|s| s.id == server).map(|s| s.icon.clone()).unwrap_or_default();
            candidates.push(Named { id: channel.to_owned(), name: label, kind: "channel".into(), icon });
        }
        let mut servers = self.servers.clone();
        servers.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        candidates.extend(servers);
        self.candidates = candidates;
    }

    /// An entry on a list as it shows: what the candidates know of it now.
    fn shown(&self, named: &Named) -> Named {
        match self.candidates.iter().find(|c| c.id == named.id && (named.kind.is_empty() || c.kind == named.kind)) {
            Some(known) => known.clone(),
            None if named.kind.is_empty() => Named { name: format!("ID {}", named.id), ..named.clone() },
            None => named.clone(),
        }
    }

    fn offered(&self, key: &str, taken: &[Named]) -> (Vec<&Named>, usize) {
        let find = self.finding.get(key).map(|f| f.trim().to_lowercase()).unwrap_or_default();
        let matching: Vec<&Named> = self
            .candidates
            .iter()
            .filter(|c| !taken.iter().any(|t| t.id == c.id))
            .filter(|c| find.is_empty() || c.name.to_lowercase().contains(&find))
            .collect();
        let more = matching.len().saturating_sub(OPTIONS);
        (matching.into_iter().take(OPTIONS).collect(), more)
    }

    /// The label a candidate's option shows: a person by name, a channel by
    /// `#name · Server`, a server by its name and "(server)".
    fn option(named: &Named) -> String {
        if named.kind == "server" { format!("{} (server)", named.name) } else { named.name.clone() }
    }

    fn list_rows(&self, index: usize, list: &str, title: &str, taken: &[Named]) -> Vec<Value> {
        let key = format!("{index}.{list}");
        let caption = if taken.is_empty() { title.to_owned() } else { format!("{title} \u{b7} {}", taken.len()) };
        let mut rows = vec![ui::row([ui::caption(&caption)])];
        for (at, named) in taken.iter().enumerate() {
            let shown = self.shown(named);
            let sub = match shown.kind.as_str() {
                "person" => "Person",
                "channel" => "Channel",
                "server" => "Server",
                _ => "Typed in an older version",
            };
            rows.push(ui::row([ui::list_row(&shown.icon, &shown.name, sub, shown.kind == "person", [ui::ghost(&format!("kw.{key}.remove.{at}"), "Remove")])]));
        }
        let (free, more) = self.offered(&key, taken);
        let finding = self.finding.get(&key).cloned().unwrap_or_default();
        if self.candidates.len() > 12 {
            rows.push(ui::row([ui::input(&format!("kw.{key}.find"), "Search for a person, channel or server", &finding)]));
        }
        if free.is_empty() {
            rows.push(ui::row([ui::muted(if !finding.is_empty() {
                "Nothing matches the search."
            } else if self.candidates.is_empty() {
                "Your friends, channels and servers load here."
            } else {
                "Nothing more to add."
            })]));
        } else {
            let options: Vec<(String, String)> = free.iter().map(|c| (Self::option(c), c.icon.clone())).collect();
            let chosen = self
                .choosing
                .get(&key)
                .filter(|chosen| options.iter().any(|(name, _)| name == *chosen))
                .cloned()
                .unwrap_or_else(|| options[0].0.clone());
            rows.push(ui::row([ui::setting_with("Add", "", [
                ui::picker_with_icons(&format!("kw.{key}.pick"), "", &options, &chosen),
                ui::small(ui::secondary(&format!("kw.{key}.add"), "Add")),
            ])]));
            if more > 0 {
                rows.push(ui::row([ui::muted(&format!("{more} more: search to find them."))]));
            }
        }
        rows
    }

    /// The Keywords part of the page: the entries, then Add keyword entry.
    pub fn rows(&self) -> Vec<Value> {
        let mut rows = vec![ui::row([ui::caption(&if self.entries.is_empty() { "Keywords".to_owned() } else { format!("Keywords \u{b7} {}", self.entries.len()) })])];
        rows.push(ui::row([ui::muted("Manage keywords")]));
        if self.entries.is_empty() {
            rows.push(ui::row([ui::empty_state("search", "No keywords yet", "Add a keyword entry, then a word or a regular expression to be told about.")]));
        }
        for (index, entry) in self.entries.iter().enumerate() {
            let title = format!("Keyword Entry {}", index + 1);
            if self.open != Some(index) {
                let find = if entry.find.is_empty() { "No keyword yet".to_owned() } else { entry.find.clone() };
                let sub = format!("{title} \u{b7} Whitelist {} \u{b7} Blacklist {}", entry.whitelist.len(), entry.blacklist.len());
                rows.push(ui::row([ui::list_row("", &find, &sub, false, [ui::ghost(&format!("kw.{index}.open"), "Edit")])]));
                continue;
            }
            let mut part = vec![
                ui::row([ui::setting_with(&title, "", [ui::small(ui::ghost(&format!("kw.{index}.close"), "Close")), ui::small(ui::ghost(&format!("kw.{index}.delete"), "Delete"))])]),
                ui::row([ui::input(&format!("kw.{index}.find"), "example|regex", &entry.find)]),
                ui::row([ui::switch(&format!("kw.{index}.ignore_case"), "Ignore Case", "", entry.ignore_case)]),
                ui::row([ui::switch(&format!("kw.{index}.ignore_bots"), "Ignore Bots", "Ignore messages from bots", entry.ignore_bots)]),
            ];
            part.extend(self.list_rows(index, "white", "Whitelist", &entry.whitelist));
            part.extend(self.list_rows(index, "black", "Blacklist", &entry.blacklist));
            part.push(ui::row([ui::setting(
                "List priority (Advanced)",
                "Which list to prioritize in case a message triggers both lists. If you are not sure, in most common scenarios it is usually set to Blacklist",
                ui::segmented(&format!("kw.{index}.priority"), &["Whitelist", "Blacklist"], if entry.whitelist_first { "Whitelist" } else { "Blacklist" }),
            )]));
            rows.push(ui::card(part.into_iter().flat_map(|row| row["cells"].as_array().cloned().unwrap_or_default())));
        }
        if self.entries.len() < MOST {
            rows.push(ui::row([ui::secondary("kw.new", "Add keyword entry")]));
        }
        rows
    }

    /// A widget of the editor was used.
    pub fn input(&mut self, id: &str, value: &str) -> Edit {
        let Some(rest) = id.strip_prefix("kw.") else { return Edit::None };
        if rest == "new" {
            if self.entries.len() >= MOST {
                return Edit::None;
            }
            self.entries.push(Entry::default());
            self.open = Some(self.entries.len() - 1);
            return Edit::Changed;
        }
        let Some((index, what)) = rest.split_once('.') else { return Edit::None };
        let Ok(index) = index.parse::<usize>() else { return Edit::None };
        if index >= self.entries.len() {
            return Edit::None;
        }
        let on = value == "true";
        match what {
            "open" => {
                self.open = Some(index);
                return Edit::Redraw;
            }
            "close" => {
                self.open = None;
                return Edit::Redraw;
            }
            "delete" => {
                self.entries.remove(index);
                self.open = None;
                return Edit::Changed;
            }
            "find" => {
                self.entries[index].find = value.chars().take(300).collect();
                return Edit::Typed;
            }
            "ignore_case" => self.entries[index].ignore_case = on,
            "ignore_bots" => self.entries[index].ignore_bots = on,
            "priority" => self.entries[index].whitelist_first = value == "Whitelist",
            _ => {
                let Some((list, action)) = what.split_once('.') else { return Edit::None };
                if list != "white" && list != "black" {
                    return Edit::None;
                }
                let key = format!("{index}.{list}");
                let taken = if list == "white" { self.entries[index].whitelist.clone() } else { self.entries[index].blacklist.clone() };
                let mut changed = taken.clone();
                match action {
                    "find" => {
                        self.finding.insert(key, value.to_owned());
                        return Edit::Redraw;
                    }
                    "pick" => {
                        self.choosing.insert(key, value.to_owned());
                        return Edit::None;
                    }
                    "add" => {
                        let chosen = self.choosing.get(&key).cloned();
                        let (free, _) = self.offered(&key, &taken);
                        let Some(pick) = free.iter().find(|c| Some(Self::option(c)) == chosen).or(free.first()).map(|c| (*c).clone()) else { return Edit::None };
                        changed.push(pick);
                    }
                    _ => {
                        let Some(at) = action.strip_prefix("remove.").and_then(|n| n.parse::<usize>().ok()).filter(|at| *at < changed.len()) else { return Edit::None };
                        changed.remove(at);
                    }
                }
                if list == "white" { self.entries[index].whitelist = changed } else { self.entries[index].blacklist = changed }
            }
        }
        Edit::Changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_rows_become_entries() {
        let entries = from_rows(&json!([{ "find": "x", "ignore_case": true, "bots": false, "only_in": "1, 2", "never_in": "", "priority": "whitelist" }])).unwrap();
        assert_eq!(entries[0].whitelist.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(), vec!["1", "2"]);
        assert!(entries[0].ignore_case && !entries[0].ignore_bots && entries[0].whitelist_first);
    }

    #[test]
    fn entries_are_added_picked_and_removed() {
        let mut editor = Editor::default();
        editor.take("kn.servers", &HostReturn::Ok(json!([{ "id": "10", "name": "Den" }])));
        editor.seen("7", "Ada", "");
        assert_eq!(editor.input("kw.new", ""), Edit::Changed);
        assert_eq!(editor.input("kw.0.find", "pizza"), Edit::Typed);
        assert_eq!(editor.input("kw.0.white.pick", "Den (server)"), Edit::None);
        assert_eq!(editor.input("kw.0.white.add", ""), Edit::Changed);
        assert_eq!(editor.entries[0].whitelist[0].id, "10");
        assert_eq!(editor.input("kw.0.black.add", ""), Edit::Changed);
        assert_eq!(editor.entries[0].blacklist[0].name, "Ada");
        let page = json!(editor.rows()).to_string();
        assert!(page.contains("Keyword Entry 1") && page.contains("kw.0.white.remove.0") && page.contains("Den"), "{page}");
        assert_eq!(editor.input("kw.0.white.remove.0", ""), Edit::Changed);
        assert!(editor.entries[0].whitelist.is_empty());
        assert_eq!(editor.input("kw.0.delete", ""), Edit::Changed);
        assert!(editor.entries.is_empty());
    }
}
