//! Hide servers: take servers and folders off the server rail, and bring them back.
//!
//! Re-implemented from the behaviour of Equicord's HideServers and
//! BetterDiscord's ServerHider (GPL-3.0); no code of them is used. Yapfast
//! hides a rail tile when a plugin marks it `hidden` (`ui.mark_place`), a
//! folder with its servers; the plugin keeps the lists itself.

use kit::discord::RailEntry;
use kit::rail::{self, PlaceMark, Spot};
use kit::{Host, MemberBadge, folders, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const SERVERS: &str = "servers";
const BUTTON: &str = "hidden";
const SECTIONS: &[(&str, &[&str])] = &[("The button and the notes", &["show_indicator", "tell_me"])];

/// A server as `servers.list` names it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Server {
    pub id: String,
    pub name: String,
    pub icon: String,
}

/// One row of what is hidden.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hidden {
    Folder { id: String, name: String, servers: usize },
    Server { id: String, name: String, icon: String },
}

#[derive(Default)]
struct HideServers {
    host: Host,
    servers: Vec<Server>,
    hidden_servers: Vec<String>,
    hidden_folders: Vec<String>,
    /// The tiles marked now, to take back the ones shown again.
    marked: Vec<(Spot, String)>,
    page_open: bool,
    dialog_open: bool,
}

/// A menu target's server: a bare guild, or `discord:<guild>`.
pub fn server_of(target: &str) -> &str {
    kit::text::server_id(target.trim())
}

/// A menu target's folder: `discord-folder:<id>`, or the bare id.
pub fn folder_of(target: &str) -> &str {
    folders::folder_of_target(target).unwrap_or_else(|| target.trim())
}

/// Adds or takes out one id; whether the list changed.
pub fn set_in(list: &mut Vec<String>, id: &str, on: bool) -> bool {
    let at = list.iter().position(|x| x == id);
    match (on, at) {
        (true, None) => {
            list.push(id.to_owned());
            true
        }
        (false, Some(at)) => {
            list.remove(at);
            true
        }
        _ => false,
    }
}

/// The servers the rail loses: hidden themselves, or in a hidden folder.
/// Servers the account left are not counted.
pub fn hidden_count(servers: &[Server], hidden: &[String], hidden_folders: &[String], rail: &[RailEntry]) -> usize {
    let in_hidden_folder = |id: &str| {
        rail.iter().any(|e| e.servers.iter().any(|s| s == id) && e.folder.as_ref().and_then(|f| f.id.as_ref()).is_some_and(|f| hidden_folders.contains(f)))
    };
    servers.iter().filter(|s| hidden.contains(&s.id) || in_hidden_folder(&s.id)).count()
}

/// What the page and the dialog list: hidden folders first, then the servers
/// hidden on their own, each in the rail's order. Ones the account has left
/// are left out.
pub fn rows(servers: &[Server], hidden: &[String], hidden_folders: &[String], rail: &[RailEntry]) -> Vec<Hidden> {
    let mut out = Vec::new();
    for entry in rail {
        let Some(folder) = entry.folder.as_ref() else { continue };
        let Some(id) = folder.id.as_ref().filter(|id| hidden_folders.contains(id)) else { continue };
        let name = folder.name.clone().filter(|n| !n.is_empty()).unwrap_or_else(|| "Folder".to_owned());
        out.push(Hidden::Folder { id: id.clone(), name, servers: entry.servers.len() });
    }
    let order: Vec<&str> = if rail.is_empty() { servers.iter().map(|s| s.id.as_str()).collect() } else { folders::servers(rail) };
    let mut listed: Vec<&Server> = servers.iter().filter(|s| hidden.contains(&s.id)).collect();
    listed.sort_by_key(|s| order.iter().position(|id| *id == s.id).unwrap_or(usize::MAX));
    for server in listed {
        out.push(Hidden::Server { id: server.id.clone(), name: server.name.clone(), icon: server.icon.clone() });
    }
    out
}

fn servers_of(answer: &HostReturn) -> Option<Vec<Server>> {
    let HostReturn::Ok(Value::Array(list)) = answer else { return None };
    Some(
        list.iter()
            .filter_map(|s| {
                Some(Server { id: s["id"].as_str()?.to_owned(), name: s["name"].as_str().unwrap_or_default().to_owned(), icon: s["icon"].as_str().unwrap_or_default().to_owned() })
            })
            .collect(),
    )
}

/// `1 server`, `3 servers`.
pub fn count(n: usize) -> String {
    if n == 1 { "1 server".to_owned() } else { format!("{n} servers") }
}

impl HideServers {
    fn rail(&self) -> Vec<RailEntry> {
        folders::read(&folders::folders().call()).unwrap_or_default()
    }

    fn load(&mut self) {
        self.hidden_servers = self.host.get("hidden_servers").unwrap_or_default();
        self.hidden_folders = self.host.get("hidden_folders").unwrap_or_default();
    }

    fn save(&mut self) {
        let (servers, folders) = (self.hidden_servers.clone(), self.hidden_folders.clone());
        self.host.put("hidden_servers", &servers);
        self.host.put("hidden_folders", &folders);
    }

    fn ask_servers(&mut self) {
        if let Some(answer) = self.host.ask(method::SERVERS_LIST, json!({}), SERVERS) {
            self.listed(&answer);
        }
    }

    fn listed(&mut self, answer: &HostReturn) {
        if let Some(list) = servers_of(answer) {
            self.servers = list;
            self.apply();
            self.redraw();
        }
    }

    /// Puts the marks on the rail: every hidden server and folder, and the
    /// button's count; takes back the ones that are shown again.
    fn apply(&mut self) {
        let wanted: Vec<(Spot, String)> = self
            .hidden_servers
            .iter()
            .map(|id| (Spot::Server, id.clone()))
            .chain(self.hidden_folders.iter().map(|id| (Spot::Folder, id.clone())))
            .collect();
        for (spot, id) in std::mem::take(&mut self.marked) {
            if !wanted.contains(&(spot, id.clone())) {
                rail::clear(spot, &id).done();
            }
        }
        for (spot, id) in &wanted {
            match spot {
                Spot::Folder => PlaceMark::folder(id).hidden(true).send(),
                _ => PlaceMark::server(id).hidden(true).send(),
            };
        }
        self.marked = wanted;
        let n = hidden_count(&self.servers, &self.hidden_servers, &self.hidden_folders, &self.rail());
        if n > 0 && self.host.boolean("show_indicator") {
            PlaceMark::rail_item(BUTTON).badge(MemberBadge::new(&n.to_string(), "accent")).tooltip(&format!("{} hidden", count(n))).send();
        } else {
            // Nothing hidden, or the count is off: the button leaves the rail (the settings page still lists them).
            PlaceMark::rail_item(BUTTON).hidden(true).send();
        }
    }

    fn name_of(&self, id: &str) -> String {
        self.servers.iter().find(|s| s.id == id).map(|s| s.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| "The server".to_owned())
    }

    /// Whether `id` is the server of the open conversation: Yapfast keeps that tile on the rail.
    fn is_open(&mut self, id: &str) -> bool {
        match self.host.ask(method::ROOMS_SELECTED, json!({}), "selected") {
            Some(HostReturn::Ok(room)) => room["server"].as_str().is_some_and(|server| kit::text::server_id(server) == id),
            _ => false,
        }
    }

    fn say(&self, words: &str) {
        if self.host.boolean("tell_me") {
            ui::toast_icon(words, "eye-off");
        }
    }

    fn hide_server(&mut self, target: &str) {
        let id = server_of(target).to_owned();
        if id.is_empty() || !set_in(&mut self.hidden_servers, &id, true) {
            return;
        }
        self.save();
        self.apply();
        self.redraw();
        let name = self.name_of(&id);
        let words = if self.is_open(&id) {
            format!("{name} is hidden. It leaves the rail when you open another server; Hidden servers, at the foot of the rail, brings it back.")
        } else {
            format!("{name} is hidden. Hidden servers, at the foot of the rail, brings it back.")
        };
        self.say(&words);
    }

    fn hide_folder(&mut self, target: &str) {
        let id = folder_of(target).to_owned();
        if id.is_empty() || !set_in(&mut self.hidden_folders, &id, true) {
            return;
        }
        self.save();
        self.apply();
        self.redraw();
        self.say("The folder and its servers are hidden. Hidden servers, at the foot of the rail, brings them back.");
    }

    fn show(&mut self, id: &str, folder: bool) {
        let changed = if folder { set_in(&mut self.hidden_folders, id, false) } else { set_in(&mut self.hidden_servers, id, false) };
        if changed {
            self.save();
            self.apply();
            self.redraw();
        }
    }

    fn show_all(&mut self) {
        if self.hidden_servers.is_empty() && self.hidden_folders.is_empty() {
            return;
        }
        self.hidden_servers.clear();
        self.hidden_folders.clear();
        self.save();
        self.apply();
        self.redraw();
        self.say("Every server and folder is back on the rail.");
    }

    /// What is hidden, as rows with a Show button each.
    fn list(&self) -> Vec<Value> {
        let shown = rows(&self.servers, &self.hidden_servers, &self.hidden_folders, &self.rail());
        if shown.is_empty() {
            return vec![ui::row([ui::empty_state("eye", "Nothing is hidden", "Right-click a server or folder on the rail and choose Hide.")])];
        }
        shown
            .into_iter()
            .map(|item| match item {
                Hidden::Folder { id, name, servers } => {
                    ui::row([ui::list_row("", &name, &format!("Folder, {}", count(servers)), false, [ui::small(ui::secondary(&format!("f.{id}"), "Show"))])])
                }
                Hidden::Server { id, name, icon } => ui::row([ui::list_row(&icon, &name, "", false, [ui::small(ui::secondary(&format!("s.{id}"), "Show"))])]),
            })
            .collect()
    }

    fn page(&self) {
        let mut rows = vec![ui::row([ui::muted("Servers and folders you hide leave the rail. Yapfast keeps the server you have open and the one your call is in on it.")])];
        rows.push(ui::row([ui::caption("Hidden")]));
        rows.extend(self.list());
        rows.push(ui::row([ui::setting_with("Show everything again", "Takes every server and folder off the hidden list.", [ui::danger("show_all", "Show all")])]));
        rows.extend(kit::form::sections(SECTIONS));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn dialog(&self) -> Value {
        let mut rows = vec![ui::row([ui::title("Hidden servers")])];
        rows.extend(self.list());
        rows.push(ui::dialog_buttons(Some(("show_all", "Show all")), ("close", "Done"), "primary"));
        ui::tree(rows)
    }

    fn redraw(&self) {
        if self.page_open {
            self.page();
        }
        if self.dialog_open {
            ui::dialog(self.dialog());
        }
    }

    /// A press on a row's Show or on Show all, from the page or the dialog.
    fn pressed(&mut self, id: &str) {
        if let Some(server) = id.strip_prefix("s.") {
            self.show(server, false);
        } else if let Some(folder) = id.strip_prefix("f.") {
            self.show(folder, true);
        } else if id == "show_all" {
            self.show_all();
        }
    }
}

impl Plugin for HideServers {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        self.load();
        self.apply();
        self.page();
        self.ask_servers();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        for (tag, answer) in &answers.replies {
            if tag == SERVERS {
                self.listed(answer);
            }
        }
        if answers.touched() {
            self.apply();
            self.page();
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } => match action.as_str() {
                "hide_server" => self.hide_server(&target),
                "hide_folder" => self.hide_folder(&target),
                "hidden" => {
                    self.dialog_open = true;
                    self.ask_servers();
                    ui::dialog(self.dialog());
                }
                _ => {}
            },
            Input::Widget { slot, id, .. } if slot == "settings.page" => {
                if id == "#opened" {
                    self.page_open = true;
                    self.ask_servers();
                    self.page();
                } else {
                    self.pressed(&id);
                }
            }
            Input::Widget { slot, id, .. } if slot == "dialog" => {
                if id == "close" {
                    self.dialog_open = false;
                    ui::clear_slot("dialog");
                } else {
                    self.pressed(&id);
                }
            }
            Input::Dismissed { slot } if slot == "dialog" => self.dialog_open = false,
            _ => {}
        }
    }
}

yapfast_plugin!(HideServers);

#[cfg(test)]
mod tests {
    use super::*;
    use kit::discord::Folder;

    fn server(id: &str, name: &str) -> Server {
        Server { id: id.into(), name: name.into(), icon: String::new() }
    }
    fn lone(id: &str) -> RailEntry {
        RailEntry { folder: None, servers: vec![id.into()] }
    }
    fn folder(id: &str, name: &str, servers: &[&str]) -> RailEntry {
        RailEntry { folder: Some(Folder { id: Some(id.into()), name: Some(name.into()), colour: None, open: None }), servers: servers.iter().map(|s| s.to_string()).collect() }
    }
    fn s(list: &[&str]) -> Vec<String> {
        list.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn targets_lose_their_network() {
        assert_eq!(server_of("discord:5"), "5");
        assert_eq!(server_of("5"), "5");
        assert_eq!(folder_of("discord-folder:7"), "7");
        assert_eq!(folder_of("7"), "7");
    }

    #[test]
    fn a_list_takes_an_id_once() {
        let mut list = s(&["1"]);
        assert!(set_in(&mut list, "2", true));
        assert!(!set_in(&mut list, "2", true));
        assert!(set_in(&mut list, "1", false));
        assert!(!set_in(&mut list, "1", false));
        assert_eq!(list, ["2"]);
    }

    #[test]
    fn the_count_includes_a_hidden_folders_servers_and_skips_left_ones() {
        let servers = [server("1", "a"), server("2", "b"), server("3", "c")];
        let rail = [lone("1"), folder("f", "F", &["2", "3"])];
        assert_eq!(hidden_count(&servers, &s(&["1", "99"]), &[], &rail), 1, "99 was left");
        assert_eq!(hidden_count(&servers, &s(&["1"]), &s(&["f"]), &rail), 3);
        assert_eq!(hidden_count(&servers, &[], &[], &rail), 0);
    }

    #[test]
    fn rows_list_folders_first_then_servers_in_the_rails_order() {
        let servers = [server("1", "a"), server("2", "b"), server("3", "c")];
        let rail = [lone("3"), lone("1"), folder("f", "Games", &["2"])];
        let shown = rows(&servers, &s(&["1", "3", "42"]), &s(&["f", "gone"]), &rail);
        assert_eq!(shown.len(), 3);
        assert_eq!(shown[0], Hidden::Folder { id: "f".into(), name: "Games".into(), servers: 1 });
        assert!(matches!(&shown[1], Hidden::Server { id, .. } if id == "3"));
        assert!(matches!(&shown[2], Hidden::Server { id, .. } if id == "1"));
    }

    #[test]
    fn counts_read_plainly() {
        assert_eq!(count(1), "1 server");
        assert_eq!(count(4), "4 servers");
    }

    #[test]
    fn manifest_parses_and_the_page_names_every_setting() {
        let manifest: yapfast_pdk::json::Value = yapfast_pdk::json::from_str(MANIFEST).expect("the manifest is JSON");
        assert!(manifest["settings"].is_array());
        assert!(kit::form::missing(MANIFEST, SECTIONS).is_empty());
    }
}
