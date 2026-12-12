//! Where the plugin works: everywhere except the servers and channels listed,
//! or only those, each picked by name from the sidebar's own lists
//! (`servers.list` and `rooms.list`), never typed as an id. Kept in storage
//! under `scope`, and drawn as one part of the plugin's own page.
//!
//! A port that holds two lists (where it works, and a separate "always here"
//! list) makes the second with [`Picker::named`]: its own storage key, which
//! is also its widgets' id prefix and its answers' tag, with its own captions
//! ([`Labels`]) and, for a list that is never "everywhere except", a fixed mode
//! ([`Picker::fixed`]).

use std::collections::HashMap;

use crate::{Host, ui};
use serde::{Deserialize, Serialize};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::wire::method;

/// One server or channel on a list, with the name it had when it was picked.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Named {
    pub id: String,
    pub name: String,
    /// The server's icon (a channel's is its server's), when it has one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub icon: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Scope {
    /// Only what is listed; otherwise everything except what is listed.
    pub allow: bool,
    /// Servers by their Discord id.
    pub servers: Vec<Named>,
    /// Channels, DMs and groups by their room id.
    pub channels: Vec<Named>,
}

impl Scope {
    /// Whether the plugin works in `room`.
    pub fn covers(&self, room: &str) -> bool {
        let server = crate::text::room_parts(room).map(|(server, _)| server).filter(|server| *server != "@me");
        let listed = self.channels.iter().any(|channel| channel.id == room)
            || server.is_some_and(|server| self.servers.iter().any(|listed| listed.id == server));
        if self.allow { listed } else { !listed }
    }

    fn list_mut(&mut self, list: &str) -> Option<&mut Vec<Named>> {
        match list {
            "servers" => Some(&mut self.servers),
            "channels" => Some(&mut self.channels),
            _ => None,
        }
    }

    fn list(&self, list: &str) -> &[Named] {
        match list {
            "servers" => &self.servers,
            _ => &self.channels,
        }
    }
}

/// The words a picker draws. The defaults are the plain scope's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Labels {
    /// The mode row's label ("Where it works").
    pub mode: String,
    /// The two modes' choices, as the segmented control says them.
    pub except: String,
    pub only: String,
    /// The two lists' captions.
    pub servers: String,
    pub channels: String,
    /// What an empty list says in each mode.
    pub empty_except: String,
    pub empty_only: String,
}

impl Default for Labels {
    fn default() -> Self {
        Labels {
            mode: "Where it works".into(),
            except: EXCEPT.into(),
            only: ONLY.into(),
            servers: "Servers".into(),
            channels: "Channels and DMs".into(),
            empty_except: "None yet, so it works in all of them.".into(),
            empty_only: "None yet. It works nowhere until you add one.".into(),
        }
    }
}

/// What the pickers offer, and what each has chosen so far.
#[derive(Debug)]
pub struct Picker {
    /// Server names by id, from `servers.list`, which answers later.
    pub server_names: HashMap<String, String>,
    /// Server icons by id, from the same answer.
    pub server_icons: HashMap<String, String>,
    candidates: HashMap<&'static str, Vec<Named>>,
    /// The sidebar's rooms, `rooms.list`'s answer.
    rooms: Vec<Value>,
    choosing: HashMap<String, String>,
    /// What each list's search field holds, which narrows its picker.
    finding: HashMap<String, String>,
    pub scope: Scope,
    loaded: bool,
    redraw: bool,
    /// The storage key, the widgets' id prefix and the answers' tag prefix.
    name: String,
    pub labels: Labels,
    /// A fixed mode: no mode row, and `scope.allow` always this.
    fixed: Option<bool>,
}

impl Default for Picker {
    fn default() -> Self {
        Picker::named("scope")
    }
}

/// The scope's two modes, as its choices say them.
pub const EXCEPT: &str = "Everywhere except these";
pub const ONLY: &str = "Only in these";

/// The most options a drop-down takes.
const OPTIONS: usize = 64;

/// The tag `servers.list`'s late answer comes back under.
pub const SERVERS_TAG: &str = "scope.servers";

impl Picker {
    /// A picker kept in storage under `name`, its widgets' ids starting
    /// `<name>.` and its late answer tagged `<name>.servers`. `name` is plain:
    /// letters, digits and `_` (the default picker's is `scope`).
    pub fn named(name: &str) -> Picker {
        Picker {
            server_names: HashMap::new(),
            server_icons: HashMap::new(),
            candidates: HashMap::new(),
            rooms: Vec::new(),
            choosing: HashMap::new(),
            finding: HashMap::new(),
            scope: Scope::default(),
            loaded: false,
            redraw: false,
            name: name.to_owned(),
            labels: Labels::default(),
            fixed: None,
        }
    }

    /// The same picker with these words.
    pub fn labels(mut self, labels: Labels) -> Picker {
        self.labels = labels;
        self
    }

    /// The same picker with one mode only and no mode row: `true` for "only
    /// in these" (an "always here" list), `false` for "everywhere except".
    pub fn fixed(mut self, allow: bool) -> Picker {
        self.fixed = Some(allow);
        self.scope.allow = allow;
        self
    }

    /// The storage key (and id prefix) it was named with.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The tag `servers.list`'s late answer comes back under.
    pub fn servers_tag(&self) -> String {
        format!("{}.servers", self.name)
    }

    /// A late answer of [`Host::ask`]: whether it was this picker's, which
    /// then wants the page drawn again (only drawn: never ask again from here).
    pub fn answered(&mut self, tag: &str, answer: &HostReturn) -> bool {
        tag == self.servers_tag() && self.servers_answered(answer)
    }

    /// Reads the kept scope once.
    pub fn load(&mut self, host: &Host) {
        if !self.loaded {
            self.loaded = true;
            self.scope = host.get(&self.name).unwrap_or_default();
            if let Some(allow) = self.fixed {
                self.scope.allow = allow;
            }
        }
    }

    /// Asks for the sidebar's servers and channels, for the pickers. The
    /// servers' names come later (`servers_answered`), which only rebuilds
    /// the pickers: asking again from there would ask for ever.
    pub fn refresh(&mut self, host: &mut Host) {
        self.rooms = match host.ask(method::ROOMS_LIST, json!({ "limit": 400 }), &format!("{}.rooms", self.name)) {
            Some(HostReturn::Ok(Value::Array(rooms))) => rooms,
            _ => Vec::new(),
        };
        if let Some(answer) = host.ask(method::SERVERS_LIST, json!({}), &self.servers_tag()) {
            self.servers_answered(&answer);
        }
        self.build();
    }

    /// The pickers' candidates, from the rooms and server names held.
    fn build(&mut self) {
        let rooms = &self.rooms;
        let mut servers: Vec<Named> = Vec::new();
        let mut channels = Vec::new();
        let mut dms = Vec::new();
        for room in rooms {
            let id = room["id"].as_str().unwrap_or_default().to_owned();
            let name = room["name"].as_str().unwrap_or_default().to_owned();
            if id.is_empty() {
                continue;
            }
            if room["dm"] == true {
                dms.push(Named { id, name, icon: String::new() });
            } else if let Some(server) = room["server"].as_str() {
                if !servers.iter().any(|known| known.id == server) {
                    servers.push(Named { id: server.to_owned(), ..Named::default() });
                }
                let server_name = self.server_names.get(server).cloned().unwrap_or_default();
                let label = if server_name.is_empty() { format!("#{name}") } else { format!("#{name} · {server_name}") };
                let icon = self.server_icons.get(server).cloned().unwrap_or_default();
                channels.push(Named { id, name: label, icon });
            }
        }
        // Servers Yapfast listed come first, by their names; any server only
        // the channels name is shown by one of its channels.
        let mut named: Vec<Named> = self
            .server_names
            .iter()
            .map(|(id, name)| Named {
                id: id.clone(),
                name: name.clone(),
                icon: self.server_icons.get(id).cloned().unwrap_or_default(),
            })
            .collect();
        named.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        for server in servers {
            if !named.iter().any(|known| known.id == server.id) {
                let first = rooms
                    .iter()
                    .find(|room| room["server"] == server.id.as_str())
                    .and_then(|room| room["name"].as_str())
                    .unwrap_or_default();
                named.push(Named { name: format!("Server with #{first}"), ..server });
            }
        }
        channels.extend(dms);
        self.candidates = HashMap::from([("servers", named), ("channels", channels)]);
    }

    /// `servers.list`'s answer: the names the pickers show, which rebuild
    /// them; the page only wants drawing again.
    pub fn servers_answered(&mut self, answer: &HostReturn) -> bool {
        let HostReturn::Ok(Value::Array(servers)) = answer else { return false };
        for server in servers {
            if let (Some(id), Some(name)) = (server["id"].as_str(), server["name"].as_str()) {
                self.server_names.insert(id.to_owned(), name.to_owned());
                if let Some(icon) = server["icon"].as_str().filter(|icon| icon.starts_with("https://")) {
                    self.server_icons.insert(id.to_owned(), icon.to_owned());
                }
            }
        }
        self.build();
        true
    }

    /// The sidebar's entry for `id` on `list` (`servers` or `channels`), with
    /// the name and icon the pickers show for it, if the lists loaded it.
    /// For a port that adds or removes an entry itself (a toggle), which
    /// then stores the scope with `host.put(picker.name(), &picker.scope)`.
    pub fn candidate(&self, list: &str, id: &str) -> Option<Named> {
        self.candidates.get(list)?.iter().find(|candidate| candidate.id == id).cloned()
    }

    /// What a list's picker offers: the candidates not listed yet that its
    /// search matches, at most a drop-down's worth, and how many more match.
    fn offered(&self, list: &str) -> (Vec<&Named>, usize) {
        let taken = self.scope.list(list);
        let find = self.finding.get(list).map(|find| find.trim().to_lowercase()).unwrap_or_default();
        let matching: Vec<&Named> = self
            .candidates
            .get(list)
            .map(|all| {
                all.iter()
                    .filter(|c| !taken.iter().any(|t| t.id == c.id))
                    .filter(|c| find.is_empty() || c.name.to_lowercase().contains(&find))
                    .collect()
            })
            .unwrap_or_default();
        let more = matching.len().saturating_sub(OPTIONS);
        (matching.into_iter().take(OPTIONS).collect(), more)
    }

    /// Whether a search field changed, so the page wants drawing again
    /// though the scope didn't change.
    pub fn take_redraw(&mut self) -> bool {
        std::mem::take(&mut self.redraw)
    }

    /// The page's rows for the scope, as Settings draws a list: the mode as
    /// a row of two choices, then each list under its caption, every entry
    /// with its icon and Remove at its end, and a search, a picker and Add
    /// under it.
    pub fn rows(&self, what: &str) -> Vec<Value> {
        let scope = &self.scope;
        let labels = &self.labels;
        let name = &self.name;
        let mode = if scope.allow { &labels.only } else { &labels.except };
        let mut rows = Vec::new();
        if self.fixed.is_none() {
            rows.push(ui::row([ui::setting(
                &labels.mode,
                what,
                ui::segmented(&format!("{name}.mode"), &[labels.except.as_str(), labels.only.as_str()], mode),
            )]));
        }
        for (list, title, singular) in [("servers", labels.servers.as_str(), "a server"), ("channels", labels.channels.as_str(), "a channel or DM")] {
            let entries = scope.list(list);
            if !rows.is_empty() {
                rows.push(ui::row([ui::divider()]));
            }
            let count = if entries.is_empty() { title.to_owned() } else { format!("{title} \u{b7} {}", entries.len()) };
            rows.push(ui::row([ui::caption(&count)]));
            if entries.is_empty() {
                rows.push(ui::row([ui::muted(if scope.allow { &labels.empty_only } else { &labels.empty_except })]));
            } else {
                for (index, entry) in entries.iter().enumerate() {
                    rows.push(ui::row([ui::list_row(
                        &entry.icon,
                        &entry.name,
                        "",
                        list == "servers",
                        [ui::ghost(&format!("{name}.remove.{list}.{index}"), "Remove")],
                    )]));
                }
            }
            let (free, more) = self.offered(list);
            let finding = self.finding.get(list).cloned().unwrap_or_default();
            if self.candidates.get(list).is_some_and(|all| all.len() > 12) {
                rows.push(ui::row([ui::input(&format!("{name}.find.{list}"), &format!("Search for {singular}"), &finding)]));
            }
            if free.is_empty() {
                rows.push(ui::row([ui::muted(if finding.is_empty() { "Nothing more to add." } else { "Nothing matches the search." })]));
            } else {
                let options: Vec<(String, String)> = free.iter().map(|c| (c.name.clone(), c.icon.clone())).collect();
                let chosen = self
                    .choosing
                    .get(list)
                    .filter(|chosen| free.iter().any(|c| &c.name == *chosen))
                    .cloned()
                    .unwrap_or_else(|| free[0].name.clone());
                let label = format!("Add {singular}");
                rows.push(ui::row([ui::setting_with(&label, "", [
                    ui::picker_with_icons(&format!("{name}.pick.{list}"), "", &options, &chosen),
                    ui::small(ui::secondary(&format!("{name}.add.{list}"), "Add")),
                ])]));
                if more > 0 {
                    rows.push(ui::row([ui::muted(&format!("{more} more: search to find them."))]));
                }
            }
        }
        rows
    }

    /// A widget of the scope's rows was used: whether the scope changed, which
    /// it has then stored.
    pub fn input(&mut self, host: &mut Host, id: &str, value: &str) -> bool {
        let Some(rest) = id.strip_prefix(self.name.as_str()).and_then(|rest| rest.strip_prefix('.')) else { return false };
        match rest {
            "mode" | "mode.block" | "mode.allow" if self.fixed.is_some() => return false,
            "mode" => self.scope.allow = value == self.labels.only,
            "mode.block" => self.scope.allow = false,
            "mode.allow" => self.scope.allow = true,
            _ => {
                if let Some(list) = rest.strip_prefix("pick.") {
                    self.choosing.insert(list.to_owned(), value.to_owned());
                    return false;
                }
                if let Some(list) = rest.strip_prefix("find.") {
                    self.finding.insert(list.to_owned(), value.to_owned());
                    self.redraw = true;
                    return false;
                }
                if let Some(list) = rest.strip_prefix("add.") {
                    let chosen = self.choosing.get(list).cloned();
                    let (free, _) = self.offered(list);
                    let pick = free
                        .iter()
                        .find(|c| Some(&c.name) == chosen.as_ref())
                        .or(free.first())
                        .map(|c| (*c).clone());
                    let Some(pick) = pick else { return false };
                    if let Some(items) = self.scope.list_mut(list) {
                        items.push(pick);
                    }
                } else if let Some(rest) = rest.strip_prefix("remove.") {
                    let Some((list, index)) = rest.split_once('.') else { return false };
                    let Ok(index) = index.parse::<usize>() else { return false };
                    match self.scope.list_mut(list) {
                        Some(items) if index < items.len() => {
                            items.remove(index);
                        }
                        _ => return false,
                    }
                } else {
                    return false;
                }
            }
        }
        host.put(&self.name, &self.scope);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(id: &str) -> Named {
        Named { id: id.into(), name: id.into(), icon: String::new() }
    }

    #[test]
    fn block_and_allow() {
        let mut scope = Scope { allow: false, servers: vec![named("10")], channels: vec![named("discord:20:21")] };
        assert!(!scope.covers("discord:10:11"));
        assert!(!scope.covers("discord:20:21"));
        assert!(scope.covers("discord:20:22"));
        assert!(scope.covers("discord:@me:5"));
        scope.allow = true;
        assert!(scope.covers("discord:10:11"));
        assert!(scope.covers("discord:20:21"));
        assert!(!scope.covers("discord:20:22"));
        assert!(!scope.covers("discord:@me:5"));
        assert!(Scope::default().covers("anything"), "nothing listed, everything counts");
    }

    #[test]
    fn a_candidate_is_found_by_id() {
        let mut picker = Picker::default();
        picker.candidates = HashMap::from([("servers", vec![named("10")]), ("channels", vec![Named { id: "discord:10:11".into(), name: "#general".into(), icon: String::new() }])]);
        assert_eq!(picker.candidate("channels", "discord:10:11").map(|n| n.name), Some("#general".to_owned()));
        assert_eq!(picker.candidate("servers", "10").map(|n| n.id), Some("10".to_owned()));
        assert!(picker.candidate("servers", "11").is_none() && picker.candidate("other", "10").is_none());
    }

    #[test]
    fn a_long_list_is_searched() {
        let mut picker = Picker::default();
        let channels: Vec<Named> = (0..100).map(|n| Named { id: format!("discord:1:{n}"), name: format!("#room{n}"), icon: String::new() }).collect();
        picker.candidates = HashMap::from([("servers", Vec::new()), ("channels", channels)]);
        let page = json!(picker.rows("Where")).to_string();
        assert!(page.contains("scope.find.channels") && page.contains("36 more"), "{page}");
        let (offered, more) = picker.offered("channels");
        assert_eq!((offered.len(), more), (64, 36));
        picker.finding.insert("channels".into(), "ROOM9".into());
        let (offered, more) = picker.offered("channels");
        assert_eq!((offered.len(), more), (11, 0), "room9 and room90 to room99");
    }

    #[test]
    fn a_named_picker_keeps_its_own_ids_and_words() {
        let mut always = Picker::named("always").labels(Labels { servers: "Always in these servers".into(), ..Labels::default() }).fixed(true);
        always.candidates = HashMap::from([("servers", vec![named("10")]), ("channels", Vec::new())]);
        let page = json!(always.rows("Where")).to_string();
        assert!(!page.contains("scope.") && !page.contains(".mode"), "no mode row and no default ids: {page}");
        assert!(page.contains("always.pick.servers") && page.contains("always.add.servers") && page.contains("Always in these servers"), "{page}");
        assert!(page.contains("It works nowhere until you add one."), "a fixed only-list says so: {page}");
        assert_eq!(always.servers_tag(), "always.servers");
        assert!(!always.answered(SERVERS_TAG, &HostReturn::Ok(json!([{ "id": "10", "name": "Den" }]))), "another picker's answer");
        assert!(always.answered("always.servers", &HostReturn::Ok(json!([{ "id": "10", "name": "Den" }]))));
        assert!(always.scope.allow && !always.scope.covers("discord:10:1"), "an only-list with nothing on it covers nothing");
        // The default keeps the old ids, words and tag.
        let plain = Picker::default();
        assert_eq!((plain.name(), plain.servers_tag().as_str()), ("scope", SERVERS_TAG));
        let page = json!(plain.rows("Where")).to_string();
        assert!(page.contains("scope.mode") && page.contains(EXCEPT) && page.contains("Channels and DMs"), "{page}");
    }

    #[test]
    fn server_names_come_from_servers_list() {
        let mut picker = Picker::default();
        assert!(!picker.servers_answered(&HostReturn::Ok(json!(true))));
        assert!(picker.servers_answered(&HostReturn::Ok(json!([{ "id": "10", "name": "Cool Server", "muted": false, "icon": "https://cdn.discordapp.com/icons/10/a.png" }]))));
        assert_eq!(picker.server_names["10"], "Cool Server");
        assert_eq!(picker.server_icons["10"], "https://cdn.discordapp.com/icons/10/a.png");
    }
}
