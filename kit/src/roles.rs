//! Lists of a server's roles, picked by name (with the role's icon and
//! colour), never typed as ids.
//!
//! The person picks a server (`servers.list`, by name with its icon), then
//! one of its roles (`servers.details`, highest first; `@everyone` left out),
//! and adds it. Roles of several servers can share one list. A list is
//! "every role except these" or "only these" (a segmented row, or one fixed
//! mode: [`Picker::fixed`]); kept in storage under the picker's name, which is
//! also its widgets' id prefix and its answers' tag prefix. Yapfast has no
//! cell that shows a colour by itself, so a role's colour is its `#rrggbb`
//! code on the row's line under its name.
//!
//! The contract is [`crate::scope::Picker`]'s: `load` once, `refresh` when the
//! page opens (it asks), `answered` for a late answer (it only says to
//! redraw, never asks again), `input` for the page's widgets, `take_redraw`.
//! A server's roles are asked for when the person picks the server (or the
//! port names one with [`Picker::choose_server`]), once each. Needs
//! `servers.read` and `storage`.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::wire::method;

use crate::{Host, ui};

/// One role on a list, with what it looked like when it was picked.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Role {
    /// Its server, as `servers.list` names it.
    pub server: String,
    #[serde(default)]
    pub server_name: String,
    pub id: String,
    pub name: String,
    /// Its RGB colour, when it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<u32>,
    /// Its icon's `https://` address, when it has one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub icon: String,
}

/// A kept list and its mode.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Roles {
    /// Only the roles listed; otherwise every role except those.
    pub allow: bool,
    pub roles: Vec<Role>,
}

impl Roles {
    /// Whether `role` of `server` is on the list, whatever the mode.
    pub fn listed(&self, server: &str, role: &str) -> bool {
        self.roles.iter().any(|listed| listed.id == role && listed.server == server)
    }

    /// Whether the plugin counts `role` of `server`: listed in "only these",
    /// not listed in "every role except these".
    pub fn covers(&self, server: &str, role: &str) -> bool {
        self.listed(server, role) == self.allow
    }

    /// Whether someone with `roles` in `server` counts: in "only these",
    /// when any of them is listed; otherwise when none of them is.
    pub fn covers_any(&self, server: &str, roles: &[String]) -> bool {
        roles.iter().any(|role| self.listed(server, role)) == self.allow
    }
}

/// The words a picker draws.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Labels {
    pub mode: String,
    pub except: String,
    pub only: String,
    /// The list's caption; its count goes after it.
    pub list: String,
    /// The server row's label.
    pub server: String,
    /// The add row's label.
    pub add: String,
    pub empty_except: String,
    pub empty_only: String,
}

impl Default for Labels {
    fn default() -> Self {
        Labels {
            mode: "Which roles".into(),
            except: EXCEPT.into(),
            only: ONLY.into(),
            list: "Roles".into(),
            server: "Server".into(),
            add: "Add a role".into(),
            empty_except: "None yet, so every role counts.".into(),
            empty_only: "None yet. No role counts until you add one.".into(),
        }
    }
}

pub const EXCEPT: &str = "Every role except these";
pub const ONLY: &str = "Only these roles";

/// The server option shown before one is picked.
const CHOOSE: &str = "Choose a server";
/// The most options a drop-down takes.
const OPTIONS: usize = 64;

#[derive(Clone, Debug)]
struct Server {
    id: String,
    name: String,
    icon: String,
}

#[derive(Debug, PartialEq, Eq)]
enum Edit {
    None,
    Redraw,
    Changed,
}

/// A list of roles, the servers and roles it offers, and what is being chosen.
#[derive(Debug)]
pub struct Picker {
    name: String,
    pub labels: Labels,
    fixed: Option<bool>,
    default_allow: bool,
    pub roles: Roles,
    servers: Vec<Server>,
    /// The server whose roles are offered.
    server: Option<String>,
    /// Each server's roles, as `servers.details` answered them.
    details: HashMap<String, Vec<Role>>,
    asked: HashSet<String>,
    /// A server picked before `servers.list` named it, kept until it does.
    choosing: String,
    finding: String,
    loaded: bool,
    redraw: bool,
    /// A server was picked: its roles want asking for (by `input`).
    want: Option<String>,
}

impl Default for Picker {
    fn default() -> Self {
        Picker::named("roles")
    }
}

impl Picker {
    /// A list kept in storage under `name` (letters, digits and `_`), its
    /// widgets' ids starting `<name>.`.
    pub fn named(name: &str) -> Picker {
        Picker {
            name: name.to_owned(),
            labels: Labels::default(),
            fixed: None,
            default_allow: false,
            roles: Roles::default(),
            servers: Vec::new(),
            server: None,
            details: HashMap::new(),
            asked: HashSet::new(),
            choosing: String::new(),
            finding: String::new(),
            loaded: false,
            redraw: false,
            want: None,
        }
    }

    pub fn labels(mut self, labels: Labels) -> Picker {
        self.labels = labels;
        self
    }

    /// One mode only, with no mode row: `true` for "only these roles".
    pub fn fixed(mut self, allow: bool) -> Picker {
        self.fixed = Some(allow);
        self.default_allow = allow;
        self.roles.allow = allow;
        self
    }

    /// Starts in "only these roles" (still switchable).
    pub fn only_at_first(mut self) -> Picker {
        self.default_allow = true;
        self.roles.allow = true;
        self
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn covers(&self, server: &str, role: &str) -> bool {
        self.roles.covers(server, role)
    }

    pub fn covers_any(&self, server: &str, roles: &[String]) -> bool {
        self.roles.covers_any(server, roles)
    }

    /// Reads the kept list once.
    pub fn load(&mut self, host: &Host) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        self.roles = host.get(&self.name).unwrap_or(Roles { allow: self.default_allow, roles: Vec::new() });
        if let Some(allow) = self.fixed {
            self.roles.allow = allow;
        }
    }

    fn tag(&self, what: &str) -> String {
        format!("{}.{what}", self.name)
    }

    /// Asks for the servers, and the chosen server's roles if they aren't
    /// known. Call it when the page opens, never from an answer.
    pub fn refresh(&mut self, host: &mut Host) {
        if let Some(answer) = host.ask(method::SERVERS_LIST, json!({}), &self.tag("servers")) {
            self.take_servers(&answer);
        }
        if let Some(server) = self.server.clone() {
            self.ask_roles(host, &server);
        }
    }

    /// Offers `server`'s roles (the open conversation's server, say), asking
    /// for them once. From a gesture or `refresh`, never from an answer.
    pub fn choose_server(&mut self, host: &mut Host, server: &str) {
        if server.is_empty() || server == "@me" {
            return;
        }
        self.server = Some(server.to_owned());
        self.ask_roles(host, server);
    }

    fn ask_roles(&mut self, host: &mut Host, server: &str) {
        if self.details.contains_key(server) || !self.asked.insert(server.to_owned()) {
            return;
        }
        if let Some(answer) = host.ask(method::SERVERS_DETAILS, json!({ "server": server }), &self.tag(&format!("roles.{server}"))) {
            self.take_roles(server, &answer);
        }
    }

    /// A late answer of [`Host::ask`]: whether it was this picker's, which
    /// then wants the page drawn again. Only drawn, never asked again.
    pub fn answered(&mut self, tag: &str, answer: &HostReturn) -> bool {
        let Some(what) = tag.strip_prefix(self.name.as_str()).and_then(|rest| rest.strip_prefix('.')) else { return false };
        if what == "servers" {
            return self.take_servers(answer);
        }
        match what.strip_prefix("roles.") {
            Some(server) => {
                let server = server.to_owned();
                self.take_roles(&server, answer)
            }
            None => false,
        }
    }

    fn take_servers(&mut self, answer: &HostReturn) -> bool {
        let HostReturn::Ok(Value::Array(servers)) = answer else { return false };
        self.servers = servers
            .iter()
            .filter_map(|server| {
                Some(Server {
                    id: server["id"].as_str()?.to_owned(),
                    name: server["name"].as_str()?.to_owned(),
                    icon: server["icon"].as_str().filter(|icon| icon.starts_with("https://")).unwrap_or_default().to_owned(),
                })
            })
            .collect();
        self.servers.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        for roles in self.details.values_mut() {
            for role in roles {
                if let Some(server) = self.servers.iter().find(|server| server.id == role.server) {
                    role.server_name = server.name.clone();
                }
            }
        }
        true
    }

    fn take_roles(&mut self, server: &str, answer: &HostReturn) -> bool {
        let HostReturn::Ok(details) = answer else {
            // Refused or failed: offer nothing, and don't ask again.
            self.details.insert(server.to_owned(), Vec::new());
            return true;
        };
        let server_name = self.server_name(server);
        let mut roles: Vec<(i64, Role)> = details["roles"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|role| {
                let id = role["id"].as_str()?;
                // `@everyone` is the server's own id: everyone has it.
                if id == server {
                    return None;
                }
                Some((
                    role["position"].as_i64().unwrap_or(0),
                    Role {
                        server: server.to_owned(),
                        server_name: server_name.clone(),
                        id: id.to_owned(),
                        name: role["name"].as_str().unwrap_or(id).to_owned(),
                        colour: role["colour"].as_u64().map(|colour| colour as u32).filter(|colour| *colour != 0),
                        icon: role["icon"].as_str().filter(|icon| icon.starts_with("https://")).unwrap_or_default().to_owned(),
                    },
                ))
            })
            .collect();
        // Highest first, as Discord lists them.
        roles.sort_by(|a, b| b.0.cmp(&a.0));
        self.details.insert(server.to_owned(), roles.into_iter().map(|(_, role)| role).collect());
        true
    }

    fn server_name(&self, server: &str) -> String {
        self.servers.iter().find(|known| known.id == server).map(|known| known.name.clone()).unwrap_or_default()
    }

    fn server_icon(&self, server: &str) -> String {
        self.servers.iter().find(|known| known.id == server).map(|known| known.icon.clone()).unwrap_or_default()
    }

    /// The chosen server's roles not listed yet that the search matches,
    /// each with a label no other has, and how many more match.
    fn offered(&self) -> (Vec<(String, &Role)>, usize) {
        let Some(server) = &self.server else { return (Vec::new(), 0) };
        let find = self.finding.trim().to_lowercase();
        let all = self.details.get(server).map(Vec::as_slice).unwrap_or_default();
        let mut seen: HashMap<&str, usize> = HashMap::new();
        let mut matching = Vec::new();
        for role in all {
            let n = seen.entry(role.name.as_str()).or_default();
            *n += 1;
            if self.roles.listed(&role.server, &role.id) || !(find.is_empty() || role.name.to_lowercase().contains(&find)) {
                continue;
            }
            let label = if *n > 1 { format!("{} ({n})", role.name) } else { role.name.clone() };
            matching.push((label, role));
        }
        let more = matching.len().saturating_sub(OPTIONS);
        matching.truncate(OPTIONS);
        (matching, more)
    }

    pub fn take_redraw(&mut self) -> bool {
        std::mem::take(&mut self.redraw)
    }

    /// The page's rows: the mode (unless fixed), the list under its caption
    /// (each role's icon or its server's, its name, its server and colour,
    /// Remove), then the server picker, a search over a long role list, the
    /// role picker and Add.
    pub fn rows(&self, what: &str) -> Vec<Value> {
        let labels = &self.labels;
        let name = &self.name;
        let mut rows = Vec::new();
        if self.fixed.is_none() {
            let mode = if self.roles.allow { &labels.only } else { &labels.except };
            rows.push(ui::row([ui::setting(
                &labels.mode,
                what,
                ui::segmented(&format!("{name}.mode"), &[labels.except.as_str(), labels.only.as_str()], mode),
            )]));
        }
        let listed = &self.roles.roles;
        let caption = if listed.is_empty() { labels.list.clone() } else { format!("{} \u{b7} {}", labels.list, listed.len()) };
        rows.push(ui::row([ui::caption(&caption)]));
        if self.fixed.is_some() && !what.is_empty() {
            rows.push(ui::row([ui::muted(what)]));
        }
        if listed.is_empty() {
            rows.push(ui::row([ui::muted(if self.roles.allow { &labels.empty_only } else { &labels.empty_except })]));
        }
        for (index, role) in listed.iter().enumerate() {
            let picture = if role.icon.is_empty() { self.server_icon(&role.server) } else { role.icon.clone() };
            let server_name = if role.server_name.is_empty() { self.server_name(&role.server) } else { role.server_name.clone() };
            rows.push(ui::row([ui::list_row(&picture, &role.name, &sub_line(&server_name, role.colour), false, [ui::ghost(
                &format!("{name}.remove.{index}"),
                "Remove",
            )])]));
        }
        if self.servers.is_empty() {
            rows.push(ui::row([ui::muted("Your servers show up here once Yapfast lists them.")]));
            return rows;
        }
        let mut options: Vec<(String, String)> = Vec::new();
        if self.server.is_none() {
            options.push((CHOOSE.to_owned(), String::new()));
        }
        options.extend(self.servers.iter().take(200).map(|server| (server.name.clone(), server.icon.clone())));
        let chosen = self.server.as_deref().map(|id| self.server_name(id)).filter(|name| !name.is_empty()).unwrap_or_else(|| CHOOSE.to_owned());
        rows.push(ui::row([ui::setting(&labels.server, "", ui::picker_with_icons(&format!("{name}.server"), "", &options, &chosen))]));
        let Some(server) = &self.server else { return rows };
        let Some(all) = self.details.get(server) else {
            rows.push(ui::row([ui::spinner("Reading the server's roles")]));
            return rows;
        };
        if all.len() > 12 {
            rows.push(ui::row([ui::input(&format!("{name}.find"), "Search for a role", &self.finding)]));
        }
        let (free, more) = self.offered();
        if free.is_empty() {
            rows.push(ui::row([ui::muted(if all.is_empty() {
                "This server has no roles to pick."
            } else if !self.finding.trim().is_empty() {
                "No role matches the search."
            } else {
                "Every role of this server is listed."
            })]));
            return rows;
        }
        let options: Vec<(String, String)> = free.iter().map(|(label, role)| (label.clone(), role.icon.clone())).collect();
        let chosen = free.iter().find(|(label, _)| *label == self.choosing).unwrap_or(&free[0]).0.clone();
        rows.push(ui::row([ui::setting_with(&labels.add, "", [
            ui::picker_with_icons(&format!("{name}.pick"), "", &options, &chosen),
            ui::small(ui::secondary(&format!("{name}.add"), "Add")),
        ])]));
        if more > 0 {
            rows.push(ui::row([ui::muted(&format!("{more} more: search to find them."))]));
        }
        rows
    }

    /// A widget of the picker's rows was used: whether the list changed,
    /// which it has then stored. Picking a server asks for its roles.
    pub fn input(&mut self, host: &mut Host, id: &str, value: &str) -> bool {
        let edit = self.edit(id, value);
        if let Some(server) = self.want.take() {
            self.ask_roles(host, &server);
        }
        match edit {
            Edit::Changed => {
                host.put(&self.name, &self.roles);
                true
            }
            Edit::Redraw => {
                self.redraw = true;
                false
            }
            Edit::None => false,
        }
    }

    fn edit(&mut self, id: &str, value: &str) -> Edit {
        let Some(rest) = id.strip_prefix(self.name.as_str()).and_then(|rest| rest.strip_prefix('.')) else { return Edit::None };
        match rest {
            "mode" if self.fixed.is_none() => {
                let allow = value == self.labels.only;
                if allow == self.roles.allow {
                    return Edit::None;
                }
                self.roles.allow = allow;
            }
            "server" => {
                let Some(server) = self.servers.iter().find(|server| server.name == value).map(|server| server.id.clone()) else {
                    return Edit::None;
                };
                if self.server.as_ref() != Some(&server) {
                    self.server = Some(server.clone());
                    self.choosing.clear();
                    self.finding.clear();
                    self.want = Some(server);
                }
                return Edit::Redraw;
            }
            "pick" => {
                self.choosing = value.to_owned();
                return Edit::None;
            }
            "find" => {
                self.finding = value.to_owned();
                return Edit::Redraw;
            }
            "add" => {
                let (free, _) = self.offered();
                let Some(pick) = free.iter().find(|(label, _)| *label == self.choosing).or(free.first()).map(|(_, role)| (*role).clone()) else {
                    return Edit::None;
                };
                self.roles.roles.push(pick);
                self.choosing.clear();
            }
            _ => {
                let Some(index) = rest.strip_prefix("remove.").and_then(|index| index.parse::<usize>().ok()) else { return Edit::None };
                if index >= self.roles.roles.len() {
                    return Edit::None;
                }
                self.roles.roles.remove(index);
            }
        }
        Edit::Changed
    }
}

/// A listed role's line: its server, and its colour's code when it has one.
fn sub_line(server: &str, colour: Option<u32>) -> String {
    match (server.is_empty(), colour) {
        (true, None) => String::new(),
        (true, Some(colour)) => format!("#{colour:06x}"),
        (false, None) => server.to_owned(),
        (false, Some(colour)) => format!("{server} \u{b7} #{colour:06x}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picker() -> Picker {
        let mut picker = Picker::named("roles");
        picker.take_servers(&HostReturn::Ok(json!([
            { "id": "s2", "name": "Dogs", "muted": false },
            { "id": "s1", "name": "Cats", "muted": false, "icon": "https://cdn.discordapp.com/icons/s1/a.png" }
        ])));
        picker.take_roles("s1", &HostReturn::Ok(json!({ "permissions": "0", "emojis": [], "stickers": [], "roles": [
            { "id": "s1", "name": "@everyone", "position": 0, "permissions": "0", "mentionable": false, "managed": false },
            { "id": "r1", "name": "Members", "position": 1, "permissions": "0", "mentionable": false, "managed": false },
            { "id": "r2", "name": "Moderator", "colour": 0x3498db, "icon": "https://cdn.discordapp.com/role-icons/r2/a.png", "position": 5,
              "permissions": "0", "mentionable": true, "managed": false },
            { "id": "r3", "name": "Members", "colour": 0, "position": 2, "permissions": "0", "mentionable": false, "managed": false }
        ] })));
        picker
    }

    #[test]
    fn roles_are_offered_highest_first() {
        let mut picker = picker();
        assert!(picker.offered().0.is_empty(), "no server picked yet");
        let page = json!(picker.rows("")).to_string();
        assert!(page.contains(CHOOSE) && page.contains("\"Cats\",\"Dogs\"") && !page.contains("roles.pick"), "{page}");
        assert_eq!(picker.edit("roles.server", "Cats"), Edit::Redraw);
        assert_eq!(picker.want.take().as_deref(), Some("s1"), "picking a server asks for its roles");
        let labels: Vec<String> = picker.offered().0.into_iter().map(|(label, _)| label).collect();
        assert_eq!(labels, ["Moderator", "Members", "Members (2)"], "@everyone left out, a second Members told apart");
        let page = json!(picker.rows("")).to_string();
        assert!(page.contains("roles.pick") && page.contains("role-icons/r2") && !page.contains(CHOOSE), "{page}");
    }

    #[test]
    fn adding_and_covering() {
        let mut picker = picker();
        picker.edit("roles.server", "Cats");
        assert_eq!(picker.edit("roles.pick", "Members (2)"), Edit::None);
        assert_eq!(picker.edit("roles.add", ""), Edit::Changed);
        assert_eq!(picker.roles.roles[0].id, "r1", "the second Members is the lower one, r1");
        assert_eq!(picker.edit("roles.add", ""), Edit::Changed, "the first offered");
        assert_eq!(picker.roles.roles[1], Role {
            server: "s1".into(), server_name: "Cats".into(), id: "r2".into(), name: "Moderator".into(), colour: Some(0x3498db),
            icon: "https://cdn.discordapp.com/role-icons/r2/a.png".into(),
        });
        assert!(!picker.covers("s1", "r2") && picker.covers("s1", "r3") && picker.covers("s2", "r2"), "a role is its server's");
        assert!(!picker.covers_any("s1", &["r3".into(), "r1".into()]) && picker.covers_any("s1", &["r3".into()]));
        assert_eq!(picker.edit("roles.mode", ONLY), Edit::Changed);
        assert!(picker.covers("s1", "r2") && !picker.covers("s1", "r3"));
        let page = json!(picker.rows("")).to_string();
        assert!(page.contains("Roles · 2") && page.contains("Cats · #3498db") && page.contains("roles.remove.1"), "{page}");
        assert!(page.contains("https://cdn.discordapp.com/icons/s1/a.png"), "a role without an icon shows its server's: {page}");
        assert_eq!(picker.edit("roles.remove.0", ""), Edit::Changed);
        assert_eq!(picker.roles.roles.len(), 1);
        assert_eq!(picker.edit("other.add", ""), Edit::None);
    }

    #[test]
    fn late_answers_and_failures() {
        let mut picker = Picker::named("pinged").fixed(true);
        assert!(json!(picker.rows("")).to_string().contains("once Yapfast lists them"));
        assert!(!picker.answered("roles.servers", &HostReturn::Ok(json!([]))), "another picker's");
        assert!(picker.answered("pinged.servers", &HostReturn::Ok(json!([{ "id": "s1", "name": "Cats", "muted": false }]))));
        picker.edit("pinged.server", "Cats");
        assert!(json!(picker.rows("")).to_string().contains("spinner"), "its roles are on their way");
        assert!(picker.answered("pinged.roles.s1", &HostReturn::Denied { reason: "no".into() }));
        assert!(json!(picker.rows("")).to_string().contains("no roles to pick"));
        assert_eq!(picker.edit("pinged.mode", EXCEPT), Edit::None, "fixed");
        assert_eq!(sub_line("", None), "");
        assert_eq!(sub_line("Cats", Some(0xff)), "Cats · #0000ff");
    }
}
