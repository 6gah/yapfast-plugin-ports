//! A list of servers picked by name, kept in a manifest string setting as
//! the original's ids separated by commas, so the value stays a real
//! setting (`settings.set`) and an id typed before still counts.
//!
//! The candidates are your servers (`servers.list`, which may answer
//! later), each with its icon. An id no candidate names is still listed, by
//! its id.

use std::collections::HashMap;

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::wire::method;

/// The tag `servers.list`'s late answer comes back under.
pub const SERVERS_TAG: &str = "servers.list";

/// The most options a drop-down takes.
const OPTIONS: usize = 64;

#[derive(Clone, Debug, Default)]
pub struct Server {
    pub id: String,
    pub name: String,
    pub icon: String,
}

#[derive(Debug, Default)]
pub struct Servers {
    candidates: Vec<Server>,
    choosing: HashMap<String, String>,
    finding: HashMap<String, String>,
    redraw: bool,
}

/// Writes a list back into its setting.
pub fn store(host: &mut Host, key: &str, ids: &[String]) {
    let _ = host.ask(method::SETTINGS_SET, json!({ "key": key, "value": ids.join(", ") }), "servers.set");
}

impl Servers {
    /// Asks for your servers.
    pub fn refresh(&mut self, host: &mut Host) {
        if let Some(answer) = host.ask(method::SERVERS_LIST, json!({}), SERVERS_TAG) {
            self.servers_answered(&answer);
        }
    }

    /// `servers.list`'s answer: only rebuilds; asking again from here would
    /// ask for ever.
    pub fn servers_answered(&mut self, answer: &HostReturn) -> bool {
        let HostReturn::Ok(Value::Array(servers)) = answer else { return false };
        self.candidates = servers
            .iter()
            .filter_map(|server| {
                Some(Server {
                    id: server["id"].as_str()?.to_owned(),
                    name: server["name"].as_str()?.to_owned(),
                    icon: server["icon"].as_str().filter(|icon| icon.starts_with("https://")).unwrap_or_default().to_owned(),
                })
            })
            .collect();
        self.candidates.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        true
    }

    fn named(&self, id: &str) -> Server {
        self.candidates.iter().find(|c| c.id == id).cloned().unwrap_or(Server { id: id.to_owned(), name: id.to_owned(), icon: String::new() })
    }

    fn offered(&self, list: &str, taken: &[String]) -> (Vec<&Server>, usize) {
        let find = self.finding.get(list).map(|find| find.trim().to_lowercase()).unwrap_or_default();
        let matching: Vec<&Server> = self
            .candidates
            .iter()
            .filter(|c| !taken.contains(&c.id))
            .filter(|c| find.is_empty() || c.name.to_lowercase().contains(&find))
            .collect();
        let more = matching.len().saturating_sub(OPTIONS);
        (matching.into_iter().take(OPTIONS).collect(), more)
    }

    /// The list's rows under its caption: each server with its icon and
    /// Remove, then a search on a long list, the picker and Add.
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
            let server = self.named(id);
            rows.push(ui::row([ui::list_row(&server.icon, &server.name, "", false, [ui::ghost(&format!("{list}.remove.{index}"), "Remove")])]));
        }
        let (free, more) = self.offered(list, taken);
        let finding = self.finding.get(list).cloned().unwrap_or_default();
        if self.candidates.len() > 12 {
            rows.push(ui::row([ui::input(&format!("{list}.find"), "Search for a server", &finding)]));
        }
        if free.is_empty() {
            rows.push(ui::row([ui::muted(if !finding.is_empty() {
                "Nothing matches the search."
            } else if self.candidates.is_empty() {
                "Your servers load here."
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
            rows.push(ui::row([ui::setting_with("Add a server", "", [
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
    fn add_and_remove() {
        let mut servers = Servers::default();
        servers.servers_answered(&HostReturn::Ok(json!([{ "id": "1", "name": "Cool", "icon": "https://cdn.discordapp.com/icons/1/a.png" }])));
        let added = servers.input("off", "off.add", "", &[]).unwrap();
        assert_eq!(added, vec!["1"]);
        let page = json!(servers.rows("off", "Guild Black List", "", "None", &added)).to_string();
        assert!(page.contains("Cool") && page.contains("off.remove.0"), "{page}");
        assert_eq!(servers.input("off", "off.remove.0", "", &added).unwrap(), Vec::<String>::new());
    }
}
