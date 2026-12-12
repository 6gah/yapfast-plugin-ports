//! Edit Servers: change how servers look on the rail, for this account's eyes only.
//!
//! Re-implemented from the behaviour of BetterDiscord's EditServers (DevilBro,
//! GPL-3.0); no code of it is used. Yapfast draws a server's tile from what a
//! plugin's `ui.mark_place` says (name, picture, tint); the plugin keeps the
//! edits itself.

use std::collections::BTreeMap;

use kit::rail::{self, PlaceMark, Spot};
use kit::{Host, ui};
use serde::{Deserialize, Serialize};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const SERVERS: &str = "servers";
const SECTIONS: &[(&str, &[&str])] = &[("Server list", &["guild_list", "add_original_tooltip"])];
/// The hosts a rail picture may come from (Yapfast fetches only these).
const CDN: [&str; 2] = ["cdn.discordapp.com", "media.discordapp.net"];

/// What one server is changed to; empty fields are left as Discord has them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Edit {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub colour: String,
}

/// A server as `servers.list` names it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Server {
    pub id: String,
    pub name: String,
    pub icon: String,
}

/// Whether `icon` is a picture on Discord's CDN, the only kind the rail loads.
pub fn cdn_picture(icon: &str) -> bool {
    let icon = icon.trim();
    icon.len() <= 512
        && icon
            .strip_prefix("https://")
            .and_then(|rest| rest.split(['/', '?', '#']).next())
            .is_some_and(|host| CDN.iter().any(|cdn| host.eq_ignore_ascii_case(cdn)))
}

impl Edit {
    pub fn name(&self) -> Option<String> {
        let name = self.name.trim();
        (!name.is_empty()).then(|| ui::clip(name, PlaceMark::NAME_CHARS))
    }

    pub fn icon(&self) -> Option<String> {
        cdn_picture(&self.icon).then(|| self.icon.trim().to_owned())
    }

    pub fn colour(&self) -> Option<String> {
        kit::own_colour(&self.colour)
    }

    /// Whether it changes anything the rail can show.
    pub fn is_empty(&self) -> bool {
        self.name().is_none() && self.icon().is_none() && self.colour().is_none()
    }

    /// The mark for `id`, with the original name as a tooltip line when asked.
    pub fn mark(&self, id: &str, original: Option<&str>, tooltip: bool) -> PlaceMark {
        let mut mark = PlaceMark::server(id);
        if let Some(name) = self.name() {
            if tooltip && let Some(original) = original.filter(|original| !original.is_empty() && *original != name) {
                mark = mark.tooltip(&format!("Originally {original}"));
            }
            mark = mark.name(&name);
        }
        if let Some(icon) = self.icon() {
            mark = mark.icon(&icon);
        }
        if let Some(colour) = self.colour() {
            mark = mark.colour(&colour);
        }
        mark
    }

    /// What the edit changes, for its row on the page.
    pub fn summary(&self) -> String {
        let mut parts = Vec::new();
        if let Some(name) = self.name() {
            parts.push(format!("Name {}", ui::clip(&name, 32)));
        }
        if self.icon().is_some() {
            parts.push("icon".to_owned());
        }
        if let Some(colour) = self.colour() {
            parts.push(colour);
        }
        parts.join(" \u{b7} ")
    }
}

/// A menu target's server: a bare guild, or `discord:<guild>`.
pub fn server_of(target: &str) -> &str {
    kit::text::server_id(target.trim())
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

/// Yapfast's tabs cell (the kit has no builder for it).
fn tabs<'a>(id: &str, pages: impl IntoIterator<Item = (&'a str, Vec<Value>)>) -> Value {
    let pages: Vec<Value> = pages.into_iter().map(|(label, rows)| json!({ "label": label, "rows": rows })).collect();
    json!({ "kind": "tabs", "id": id, "tabs": pages })
}

#[derive(Default)]
struct EditServers {
    host: Host,
    servers: Vec<Server>,
    /// Whom the open dialog edits, and what it holds so far.
    editing: Option<(String, Edit)>,
    /// Whether the dialog asks to reset every server.
    confirming: bool,
    /// The tiles marked now, to take back the ones no longer changed.
    marked: Vec<String>,
    /// The server picked on the page, to edit.
    picked: String,
    page_open: bool,
}

impl EditServers {
    fn edits(&self) -> BTreeMap<String, Edit> {
        self.host.get("edits").unwrap_or_default()
    }

    fn save(&mut self, edits: &BTreeMap<String, Edit>) {
        self.host.put("edits", edits);
    }

    fn server(&self, id: &str) -> Option<&Server> {
        self.servers.iter().find(|server| server.id == id)
    }

    fn name_of(&self, id: &str) -> String {
        self.server(id).map(|server| server.name.clone()).filter(|name| !name.is_empty()).unwrap_or_else(|| "The server".to_owned())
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

    /// Puts the marks on the rail: one per changed server; takes back the ones
    /// that are no longer changed (or all, with the Server list switch off).
    fn apply(&mut self) {
        let edits = if self.host.boolean("guild_list") { self.edits() } else { BTreeMap::new() };
        let tooltip = self.host.boolean("add_original_tooltip");
        let wanted: Vec<String> = edits.iter().filter(|(_, edit)| !edit.is_empty()).map(|(id, _)| id.clone()).collect();
        for id in std::mem::take(&mut self.marked) {
            if !wanted.contains(&id) {
                rail::clear(Spot::Server, &id).done();
            }
        }
        for id in &wanted {
            let original = self.server(id).map(|server| server.name.clone());
            edits[id].mark(id, original.as_deref(), tooltip).send();
        }
        self.marked = wanted;
    }

    /// What the picker shows for a server: its name, and `name \u{b7} id` for
    /// a server whose name another one shares, so each can be picked.
    fn label_of(&self, server: &Server) -> String {
        if self.servers.iter().filter(|other| other.name == server.name).count() > 1 {
            format!("{} \u{b7} {}", server.name, server.id)
        } else {
            server.name.clone()
        }
    }

    fn picker_options(&self) -> Vec<(String, String)> {
        self.servers.iter().map(|server| (self.label_of(server), server.icon.clone())).collect()
    }

    /// The plugin's page: the settings, Changed Servers with Edit and Remove on
    /// each, a server to edit by name, and Reset all.
    fn page(&self) {
        let edits = self.edits();
        let mut rows = vec![ui::row([ui::muted("Changes are on this computer only. The new name, icon and tint show on the server's tile on the rail.")])];
        rows.extend(kit::form::sections(SECTIONS));
        let changed: Vec<(&String, &Edit)> = edits.iter().filter(|(_, edit)| !edit.is_empty()).collect();
        let caption = if changed.is_empty() { "Changed Servers".to_owned() } else { format!("Changed Servers \u{b7} {}", changed.len()) };
        rows.push(ui::row([ui::caption(&caption)]));
        if changed.is_empty() {
            rows.push(ui::row([ui::empty_state("pencil", "No server changed yet", "Pick one below, or right-click a server and choose Local server settings.")]));
        }
        for (id, edit) in &changed {
            let picture = edit.icon().or_else(|| self.server(id).map(|server| server.icon.clone())).unwrap_or_default();
            let name = self.server(id).map(|server| server.name.clone()).filter(|name| !name.is_empty()).unwrap_or_else(|| format!("Server {id}"));
            rows.push(ui::row([ui::list_row(&picture, &name, &edit.summary(), false, [
                ui::ghost(&format!("open.{id}"), "Edit"),
                ui::ghost(&format!("remove.{id}"), "Remove"),
            ])]));
        }
        if !self.servers.is_empty() {
            let options = self.picker_options();
            let value = self.server(&self.picked).map(|server| self.label_of(server)).unwrap_or_default();
            rows.push(ui::row([ui::caption("Edit a server")]));
            rows.push(ui::row([ui::picker_with_icons("pick", "Server", &options, &value), ui::primary("edit_picked", "Edit")]));
        }
        if !changed.is_empty() {
            rows.push(ui::row([ui::setting("Reset all", "Every changed server goes back to how Discord shows it.", ui::small(ui::danger("reset_all", "Reset")))]));
        }
        ui::set_slot("settings.page", ui::tree(rows));
    }

    /// EditServers' "Change Server Settings" window: the server's name under
    /// the header, a Server tab (name, icon) and a Colour tab, and Save.
    fn dialog(&self) {
        let Some((id, edit)) = &self.editing else { return };
        let original = self.name_of(id);
        let picture = self.server(id).map(|server| server.icon.clone()).unwrap_or_default();
        let mut server = ui::group("Server Name", [ui::row([ui::input("name", &ui::clip(&original, 64), &edit.name)])]);
        server.extend(ui::group("Server Icon", [
            ui::row([ui::input("icon", &ui::clip(&picture, 64), &edit.icon)]),
            ui::row([ui::muted("A picture on Discord's CDN (cdn.discordapp.com or media.discordapp.net). Yapfast loads no other address on the rail.")]),
        ]));
        let colour = ui::group("Server Colour", [
            ui::row([ui::color("colour", &edit.colour)]),
            ui::row([ui::muted("Tints the server's tile while it sits in an open folder.")]),
        ]);
        let rows = vec![
            ui::row([ui::title("Local server settings")]),
            ui::row([ui::muted(&original)]),
            ui::row([tabs("tab", [("Server", server), ("Colour", colour)])]),
            ui::end_buttons([ui::danger("reset", "Reset server"), ui::primary("save", "Save")]),
        ];
        ui::dialog(ui::tree(rows));
    }

    fn open(&mut self, id: &str) {
        if id.is_empty() {
            return;
        }
        self.confirming = false;
        let edit = self.edits().get(id).cloned().unwrap_or_default();
        self.editing = Some((id.to_owned(), edit));
        if self.server(id).is_none() {
            self.ask_servers();
        }
        self.dialog();
    }

    fn remove(&mut self, id: &str) -> bool {
        let mut edits = self.edits();
        let had = edits.remove(id).is_some();
        if had {
            self.save(&edits);
            self.apply();
        }
        had
    }

    fn redraw(&self) {
        if self.page_open {
            self.page();
        }
    }
}

impl Plugin for EditServers {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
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

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        // A server joined or left: the list the page picks from and the
        // "Originally <name>" tooltips follow it.
        if matches!(event.kind().to_string().as_str(), "server_join" | "server_remove") {
            self.ask_servers();
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } => {
                let id = server_of(&target).to_owned();
                match action.as_str() {
                    "edit" => self.open(&id),
                    "reset" => {
                        if self.remove(&id) {
                            self.redraw();
                            ui::toast(&format!("Reset {}", self.name_of(&id)));
                        }
                    }
                    _ => {}
                }
            }
            Input::Widget { slot, id, value, .. } if slot == "settings.page" => {
                if id == "#opened" {
                    self.page_open = true;
                    self.ask_servers();
                    self.page();
                } else if id == "pick" {
                    self.picked = self.servers.iter().find(|server| self.label_of(server) == value).map(|server| server.id.clone()).unwrap_or_default();
                } else if id == "edit_picked" {
                    let picked = self.picked.clone();
                    self.open(&picked);
                } else if id == "reset_all" {
                    self.editing = None;
                    self.confirming = true;
                    ui::dialog(ui::tree([
                        ui::row([ui::title("Reset all")]),
                        ui::row([ui::text("Are you sure you want to reset all Servers?")]),
                        ui::dialog_buttons(Some(("cancel", "Cancel")), ("reset_all_yes", "Reset"), "danger"),
                    ]));
                } else if let Some(server) = id.strip_prefix("open.") {
                    self.open(server);
                } else if let Some(server) = id.strip_prefix("remove.") {
                    self.remove(server);
                    self.page();
                }
            }
            Input::Widget { slot, id, .. } if slot == "dialog" && self.confirming => {
                self.confirming = false;
                ui::clear_slot("dialog");
                if id == "reset_all_yes" {
                    self.save(&BTreeMap::new());
                    self.apply();
                    self.page();
                    ui::toast("Reset every changed server");
                }
            }
            Input::Widget { slot, id, value, .. } if slot == "dialog" => {
                let Some((server, edit)) = self.editing.as_mut() else { return };
                match id.as_str() {
                    "name" => edit.name = value,
                    "icon" => edit.icon = value,
                    // Each keystroke comes: only a whole colour is kept.
                    "colour" => {
                        if let Some(colour) = ui::hex_colour(&value) {
                            edit.colour = colour;
                        } else if value.trim().is_empty() {
                            edit.colour.clear();
                        }
                    }
                    "save" | "reset" => {
                        let server = server.clone();
                        let edit = edit.clone();
                        let mut edits = self.edits();
                        let saved = id == "save" && !edit.is_empty();
                        let dropped_icon = id == "save" && !edit.icon.trim().is_empty() && edit.icon().is_none();
                        if saved {
                            edits.insert(server.clone(), edit);
                        } else {
                            edits.remove(&server);
                        }
                        self.save(&edits);
                        self.editing = None;
                        ui::clear_slot("dialog");
                        self.apply();
                        self.page();
                        let name = self.name_of(&server);
                        ui::toast(&if dropped_icon {
                            format!("Saved {name}, but the icon is not a Discord CDN picture, so the rail keeps the old one")
                        } else if saved {
                            format!("Saved {name}'s Local server settings")
                        } else {
                            format!("Reset {name}")
                        });
                    }
                    _ => {}
                }
            }
            Input::Dismissed { slot } if slot == "dialog" => {
                self.editing = None;
                self.confirming = false;
            }
            _ => {}
        }
    }
}

yapfast_plugin!(EditServers);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_discord_cdn_pictures_are_icons() {
        assert!(cdn_picture("https://cdn.discordapp.com/icons/1/a.png"));
        assert!(cdn_picture(" https://media.discordapp.net/x.png?size=64 "));
        for bad in ["", "http://cdn.discordapp.com/a.png", "https://evil.example/a.png", "https://cdn.discordapp.com.evil.example/a.png", "asset:a.png"] {
            assert!(!cdn_picture(bad), "{bad}");
        }
    }

    #[test]
    fn an_edit_with_nothing_the_rail_can_show_is_empty() {
        assert!(Edit::default().is_empty());
        assert!(Edit { icon: "https://x.test/a.png".into(), colour: "#12".into(), ..Edit::default() }.is_empty());
        assert!(!Edit { name: " Home ".into(), ..Edit::default() }.is_empty());
    }

    #[test]
    fn targets_lose_their_network() {
        assert_eq!(server_of("discord:5"), "5");
        assert_eq!(server_of("5"), "5");
    }

    #[test]
    fn the_original_name_is_a_tooltip_only_for_a_new_name() {
        let edit = Edit { name: "Home".into(), ..Edit::default() };
        let with = yapfast_pdk::json::to_value(edit.mark("1", Some("Lantern"), true)).unwrap();
        assert_eq!(with["tooltip"], "Originally Lantern");
        assert_eq!(with["name"], "Home");
        assert!(yapfast_pdk::json::to_value(edit.mark("1", Some("Lantern"), false)).unwrap().get("tooltip").is_none());
        assert!(yapfast_pdk::json::to_value(edit.mark("1", Some("Home"), true)).unwrap().get("tooltip").is_none());
    }

    #[test]
    fn manifest_parses_and_the_page_names_every_setting() {
        let manifest: yapfast_pdk::json::Value = yapfast_pdk::json::from_str(MANIFEST).expect("the manifest is JSON");
        assert!(manifest["settings"].is_array());
        assert!(kit::form::missing(MANIFEST, SECTIONS).is_empty());
    }
}
