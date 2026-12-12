//! A list of channels picked by name, kept in a manifest string setting as
//! the original's ids separated by commas, so the value stays a real
//! setting (`settings.set`) and an id typed before still counts.
//!
//! The candidates are the sidebar's channels (`rooms.list`), each named
//! `#channel · Server` with its server's icon (`servers.list`, which answers
//! later). An id no candidate names is still listed, by its id.

use std::collections::HashMap;

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::wire::method;

/// The tag `servers.list`'s late answer comes back under.
pub const SERVERS_TAG: &str = "channels.servers";

/// The most options a drop-down takes.
const OPTIONS: usize = 64;

#[derive(Clone, Debug, Default)]
pub struct Channel {
    /// The channel's own id: the last part of its room id.
    pub id: String,
    pub name: String,
    pub icon: String,
}

#[derive(Debug, Default)]
pub struct Channels {
    rooms: Vec<Value>,
    server_names: HashMap<String, String>,
    server_icons: HashMap<String, String>,
    candidates: Vec<Channel>,
    choosing: HashMap<String, String>,
    finding: HashMap<String, String>,
    redraw: bool,
}

/// The ids a string setting holds, split as the original splits them.
pub fn ids(value: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for id in value.split([',', ' ', '\n']).map(str::trim).filter(|id| !id.is_empty()) {
        if !out.iter().any(|known| known == id) {
            out.push(id.to_owned());
        }
    }
    out
}

/// A room id's channel part (`discord:1:2` is `2`).
pub fn channel_of(room: &str) -> &str {
    kit::text::room_parts(room).map(|(_, channel)| channel).unwrap_or(room)
}

/// Writes a list back into its setting.
pub fn store(host: &mut Host, key: &str, ids: &[String]) {
    let _ = host.ask(method::SETTINGS_SET, json!({ "key": key, "value": ids.join(", ") }), "channels.set");
}

impl Channels {
    /// Asks for the sidebar's channels and the servers' names.
    pub fn refresh(&mut self, host: &mut Host) {
        if let Some(HostReturn::Ok(Value::Array(rooms))) = host.ask(method::ROOMS_LIST, json!({ "limit": 400 }), "channels.rooms") {
            self.rooms = rooms;
        }
        if let Some(answer) = host.ask(method::SERVERS_LIST, json!({}), SERVERS_TAG) {
            self.servers_answered(&answer);
        }
        self.build();
    }

    /// `servers.list`'s answer: only rebuilds; asking again from here would
    /// ask for ever.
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

    fn build(&mut self) {
        self.candidates = self
            .rooms
            .iter()
            .filter(|room| room["dm"] != true)
            .filter_map(|room| {
                let id = room["id"].as_str()?;
                let server = room["server"].as_str()?;
                let name = room["name"].as_str().unwrap_or_default();
                let server_name = self.server_names.get(server).cloned().unwrap_or_default();
                Some(Channel {
                    id: channel_of(id).to_owned(),
                    name: if server_name.is_empty() { format!("#{name}") } else { format!("#{name} \u{b7} {server_name}") },
                    icon: self.server_icons.get(server).cloned().unwrap_or_default(),
                })
            })
            .collect();
    }

    fn named(&self, id: &str) -> Channel {
        self.candidates.iter().find(|c| c.id == id).cloned().unwrap_or(Channel { id: id.to_owned(), name: id.to_owned(), icon: String::new() })
    }

    fn offered(&self, list: &str, taken: &[String]) -> (Vec<&Channel>, usize) {
        let find = self.finding.get(list).map(|find| find.trim().to_lowercase()).unwrap_or_default();
        let matching: Vec<&Channel> = self
            .candidates
            .iter()
            .filter(|c| !taken.contains(&c.id))
            .filter(|c| find.is_empty() || c.name.to_lowercase().contains(&find))
            .collect();
        let more = matching.len().saturating_sub(OPTIONS);
        (matching.into_iter().take(OPTIONS).collect(), more)
    }

    /// The list's rows under its caption: each channel with its server's
    /// icon and Remove, then a search on a long sidebar, the picker and Add.
    pub fn rows(&self, list: &str, caption: &str, description: &str, empty: &str, taken: &[String]) -> Vec<Value> {
        let title = if taken.is_empty() { caption.to_owned() } else { format!("{caption} \u{b7} {}", taken.len()) };
        let mut rows = vec![ui::row([ui::caption(&title)])];
        if !description.is_empty() {
            rows.push(ui::row([ui::muted(description)]));
        }
        if taken.is_empty() {
            rows.push(ui::row([ui::muted(empty)]));
        }
        for (index, id) in taken.iter().enumerate() {
            let channel = self.named(id);
            rows.push(ui::row([ui::list_row(&channel.icon, &channel.name, "", false, [ui::ghost(&format!("{list}.remove.{index}"), "Remove")])]));
        }
        let (free, more) = self.offered(list, taken);
        let finding = self.finding.get(list).cloned().unwrap_or_default();
        if self.candidates.len() > 12 {
            rows.push(ui::row([ui::input(&format!("{list}.find"), "Search for a channel", &finding)]));
        }
        if free.is_empty() {
            rows.push(ui::row([ui::muted(if !finding.is_empty() {
                "Nothing matches the search."
            } else if self.candidates.is_empty() {
                "Your channels load here."
            } else {
                "Nothing more to add."
            })]));
        } else {
            let options: Vec<(String, String)> = free.iter().map(|c| (c.name.clone(), c.icon.clone())).collect();
            let chosen = self
                .choosing
                .get(list)
                .filter(|chosen| free.iter().any(|c| &c.name == *chosen))
                .cloned()
                .unwrap_or_else(|| free[0].name.clone());
            rows.push(ui::row([ui::setting_with("Add a channel", "", [
                ui::picker_with_icons(&format!("{list}.pick"), "", &options, &chosen),
                ui::small(ui::secondary(&format!("{list}.add"), "Add")),
            ])]));
            if more > 0 {
                rows.push(ui::row([ui::muted(&format!("{more} more: search to find them."))]));
            }
        }
        rows
    }

    /// A widget of `list`'s rows was used: the list as it is now when it
    /// changed (the caller stores it).
    pub fn input(&mut self, list: &str, id: &str, value: &str, taken: &[String]) -> Option<Vec<String>> {
        let rest = id.strip_prefix(list)?.strip_prefix('.')?;
        match rest {
            "pick" => {
                self.choosing.insert(list.to_owned(), value.to_owned());
                None
            }
            "find" => {
                self.finding.insert(list.to_owned(), value.to_owned());
                self.redraw = true;
                None
            }
            "add" => {
                let chosen = self.choosing.get(list).cloned();
                let (free, _) = self.offered(list, taken);
                let pick = free.iter().find(|c| Some(&c.name) == chosen.as_ref()).or(free.first())?.id.clone();
                let mut out = taken.to_vec();
                out.push(pick);
                Some(out)
            }
            _ => {
                let index: usize = rest.strip_prefix("remove.")?.parse().ok()?;
                (index < taken.len()).then(|| {
                    let mut out = taken.to_vec();
                    out.remove(index);
                    out
                })
            }
        }
    }

    /// Whether a search changed, so the page wants drawing again.
    pub fn take_redraw(&mut self) -> bool {
        std::mem::take(&mut self.redraw)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_split_as_the_original() {
        assert_eq!(ids("1, 2 3\n4,,2"), vec!["1", "2", "3", "4"]);
        assert_eq!(channel_of("discord:5:6"), "6");
    }

    #[test]
    fn add_and_remove() {
        let mut channels = Channels::default();
        channels.rooms = vec![json!({ "id": "discord:1:7", "name": "art", "server": "1" }), json!({ "id": "discord:@me:9", "name": "ada", "dm": true })];
        channels.servers_answered(&HostReturn::Ok(json!([{ "id": "1", "name": "Cool", "icon": "https://cdn.discordapp.com/icons/1/a.png" }])));
        assert_eq!(channels.candidates.len(), 1, "DMs aren't channels");
        assert_eq!(channels.candidates[0].name, "#art \u{b7} Cool");
        let added = channels.input("ignored", "ignored.add", "", &[]).unwrap();
        assert_eq!(added, vec!["7"]);
        let page = json!(channels.rows("ignored", "Ignored Channels", "", "None", &added)).to_string();
        assert!(page.contains("#art") && page.contains("ignored.remove.0"), "{page}");
        assert_eq!(channels.input("ignored", "ignored.remove.0", "", &added).unwrap(), Vec::<String>::new());
        assert!(channels.input("other", "ignored.add", "", &[]).is_none());
    }
}
