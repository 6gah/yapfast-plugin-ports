//! Custom Folder Icons: a picture (and a colour) for a server folder, local to this computer.
//!
//! Re-implemented from the behaviour of Equicord's CustomFolderIcons (GPL-3.0,
//! sadan); no code of it is used. Yapfast draws a folder from what a plugin's
//! `ui.mark_place` (place `folder`) says; the plugin keeps the choices itself.

use std::collections::BTreeMap;

use kit::folders;
use kit::rail::{self, PlaceMark, Spot};
use kit::{Host, ui};
use serde::{Deserialize, Serialize};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::discord::RailEntry;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const SERVERS: &str = "servers";
const FOLDERS: &str = "folders";
const SECTIONS: &[(&str, &[&str])] = &[("Folder icons", &["show_icons"])];
/// The hosts a rail picture may come from (Yapfast fetches only these).
const CDN: [&str; 2] = ["cdn.discordapp.com", "media.discordapp.net"];

/// What one folder is changed to; empty fields are left as Yapfast has them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    /// The picture of the closed folder.
    #[serde(default)]
    pub icon: String,
    /// The folder's own colour.
    #[serde(default)]
    pub colour: String,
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

impl Choice {
    pub fn icon(&self) -> Option<String> {
        cdn_picture(&self.icon).then(|| self.icon.trim().to_owned())
    }

    pub fn colour(&self) -> Option<String> {
        kit::own_colour(&self.colour)
    }

    /// Whether it changes anything the rail can show.
    pub fn is_empty(&self) -> bool {
        self.icon().is_none() && self.colour().is_none()
    }

    pub fn mark(&self, id: &str) -> PlaceMark {
        let mut mark = PlaceMark::folder(id);
        if let Some(icon) = self.icon() {
            mark = mark.icon(&icon);
        }
        if let Some(colour) = self.colour() {
            mark = mark.colour(&colour);
        }
        mark
    }

    pub fn summary(&self) -> String {
        let mut parts = Vec::new();
        if self.icon().is_some() {
            parts.push("Picture".to_owned());
        }
        if let Some(colour) = self.colour() {
            parts.push(format!("Colour {colour}"));
        }
        parts.join(" \u{b7} ")
    }
}

/// A folder the page and the dialog can name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Place {
    pub id: String,
    pub name: Option<String>,
    pub servers: Vec<String>,
}

/// The folders (with an id) of a rail list.
pub fn places(list: &[RailEntry]) -> Vec<Place> {
    list.iter()
        .filter_map(|entry| {
            let folder = entry.folder.as_ref()?;
            let id = folder.id.clone().filter(|id| !id.is_empty())?;
            Some(Place { id, name: folder.name.clone().filter(|n| !n.trim().is_empty()), servers: entry.servers.clone() })
        })
        .collect()
}

/// Yapfast's tabs cell (the kit has no builder for it).
fn tabs<'a>(id: &str, pages: impl IntoIterator<Item = (&'a str, Vec<Value>)>) -> Value {
    let pages: Vec<Value> = pages.into_iter().map(|(label, rows)| json!({ "label": label, "rows": rows })).collect();
    json!({ "kind": "tabs", "id": id, "tabs": pages })
}

#[derive(Default)]
struct CustomFolderIcons {
    host: Host,
    folders: Vec<Place>,
    /// Server id -> name, to name a folder that has none the way Discord does.
    names: BTreeMap<String, String>,
    editing: Option<(String, Choice)>,
    confirming: bool,
    marked: Vec<String>,
    picked: String,
    page_open: bool,
}

impl CustomFolderIcons {
    fn choices(&self) -> BTreeMap<String, Choice> {
        self.host.get("choices").unwrap_or_default()
    }

    fn save(&mut self, choices: &BTreeMap<String, Choice>) {
        self.host.put("choices", choices);
    }

    fn place(&self, id: &str) -> Option<&Place> {
        self.folders.iter().find(|p| p.id == id)
    }

    /// A folder's name, or its servers' names as Discord names an unnamed one.
    fn name_of(&self, id: &str) -> String {
        let Some(place) = self.place(id) else { return format!("Folder {id}") };
        if let Some(name) = &place.name {
            return name.clone();
        }
        let names: Vec<&str> = place.servers.iter().filter_map(|s| self.names.get(s).map(String::as_str)).take(3).collect();
        if names.is_empty() { "Folder".to_owned() } else { ui::clip(&names.join(", "), 48) }
    }

    /// What the picker shows: the name, and `name \u{b7} id` where two share one.
    fn label_of(&self, place: &Place) -> String {
        let name = self.name_of(&place.id);
        if self.folders.iter().filter(|p| self.name_of(&p.id) == name).count() > 1 { format!("{name} \u{b7} {}", place.id) } else { name }
    }

    fn ask(&mut self) {
        if let Some(answer) = folders::folders().ask(&mut self.host, FOLDERS) {
            self.listed(&answer);
        }
        if let Some(answer) = self.host.ask(method::SERVERS_LIST, json!({}), SERVERS) {
            self.servers_listed(&answer);
        }
    }

    fn listed(&mut self, answer: &HostReturn) {
        if let Some(list) = folders::read(answer) {
            self.folders = places(&list);
            self.redraw();
        }
    }

    fn servers_listed(&mut self, answer: &HostReturn) {
        if let HostReturn::Ok(Value::Array(list)) = answer {
            self.names = list.iter().filter_map(|s| Some((s["id"].as_str()?.to_owned(), s["name"].as_str()?.to_owned()))).collect();
            self.redraw();
        }
    }

    /// One mark per changed folder; takes back the ones no longer changed
    /// (all of them with the switch off).
    fn apply(&mut self) {
        let choices = if self.host.boolean("show_icons") { self.choices() } else { BTreeMap::new() };
        let wanted: Vec<String> = choices.iter().filter(|(_, c)| !c.is_empty()).map(|(id, _)| id.clone()).collect();
        for id in std::mem::take(&mut self.marked) {
            if !wanted.contains(&id) {
                rail::clear(Spot::Folder, &id).done();
            }
        }
        for id in &wanted {
            choices[id].mark(id).send();
        }
        self.marked = wanted;
    }

    fn page(&self) {
        let choices = self.choices();
        let mut rows = vec![ui::row([ui::muted("Changes are on this computer only. The picture shows on the closed folder; the colour is the folder's own on this computer.")])];
        rows.extend(kit::form::sections(SECTIONS));
        let changed: Vec<(&String, &Choice)> = choices.iter().filter(|(_, c)| !c.is_empty()).collect();
        let caption = if changed.is_empty() { "Changed Folders".to_owned() } else { format!("Changed Folders \u{b7} {}", changed.len()) };
        rows.push(ui::row([ui::caption(&caption)]));
        if changed.is_empty() {
            rows.push(ui::row([ui::empty_state("folder", "No folder changed yet", "Pick one below, or right-click a folder and choose Change folder icon.")]));
        }
        for (id, choice) in &changed {
            rows.push(ui::row([ui::list_row(&choice.icon().unwrap_or_default(), &self.name_of(id), &choice.summary(), false, [
                ui::ghost(&format!("open.{id}"), "Edit"),
                ui::ghost(&format!("remove.{id}"), "Remove"),
            ])]));
        }
        if !self.folders.is_empty() {
            let options: Vec<(String, String)> =
                self.folders.iter().map(|p| (self.label_of(p), choices.get(&p.id).and_then(Choice::icon).unwrap_or_default())).collect();
            let value = self.place(&self.picked).map(|p| self.label_of(p)).unwrap_or_default();
            rows.push(ui::row([ui::caption("Edit a folder")]));
            rows.push(ui::row([ui::picker_with_icons("pick", "Folder", &options, &value), ui::primary("edit_picked", "Edit")]));
        }
        if !changed.is_empty() {
            rows.push(ui::row([ui::setting("Reset all", "Every changed folder goes back to how Yapfast draws it.", ui::small(ui::danger("reset_all", "Reset")))]));
        }
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn dialog(&self) {
        let Some((id, choice)) = &self.editing else { return };
        let icon = ui::group("Folder Icon", [
            ui::row([ui::input("icon", "https://cdn.discordapp.com/...", &choice.icon)]),
            ui::row([ui::muted("A picture on Discord's CDN (cdn.discordapp.com or media.discordapp.net). Yapfast loads no other address on the rail.")]),
        ]);
        let tint = ui::group("Folder Colour", [
            ui::row([ui::color("colour", &choice.colour)]),
            ui::row([ui::muted("The folder's colour on this computer: its background while closed, its icon and strip while open.")]),
        ]);
        let rows = vec![
            ui::row([ui::title("Change folder icon")]),
            ui::row([ui::muted(&self.name_of(id))]),
            ui::row([tabs("tab", [("Closed", icon), ("Colour", tint)])]),
            ui::end_buttons([ui::danger("reset", "Unset"), ui::primary("save", "Save")]),
        ];
        ui::dialog(ui::tree(rows));
    }

    fn open(&mut self, id: &str) {
        if id.is_empty() {
            return;
        }
        self.confirming = false;
        let choice = self.choices().get(id).cloned().unwrap_or_default();
        self.editing = Some((id.to_owned(), choice));
        if self.place(id).is_none() {
            self.ask();
        }
        self.dialog();
    }

    fn remove(&mut self, id: &str) -> bool {
        let mut choices = self.choices();
        let had = choices.remove(id).is_some();
        if had {
            self.save(&choices);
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

impl Plugin for CustomFolderIcons {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        self.apply();
        self.page();
        self.ask();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        for (tag, answer) in &answers.replies {
            match tag.as_str() {
                FOLDERS => self.listed(answer),
                SERVERS => self.servers_listed(answer),
                _ => {}
            }
        }
        if answers.touched() {
            self.apply();
            self.page();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if event.kind().to_string() == "folders_change"
            && let Some(list) = folders::changed(event.payload())
        {
            self.folders = places(&list);
            self.redraw();
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } => {
                let Some(id) = folders::folder_of_target(&target).map(str::to_owned) else { return };
                match action.as_str() {
                    "edit" => self.open(&id),
                    "reset" => {
                        if self.remove(&id) {
                            self.redraw();
                            ui::toast(&format!("Reset the icon of {}", self.name_of(&id)));
                        }
                    }
                    _ => {}
                }
            }
            Input::Widget { slot, id, value, .. } if slot == "settings.page" => {
                if id == "#opened" {
                    self.page_open = true;
                    self.ask();
                    self.page();
                } else if id == "pick" {
                    self.picked = self.folders.iter().find(|p| self.label_of(p) == value).map(|p| p.id.clone()).unwrap_or_default();
                } else if id == "edit_picked" {
                    let picked = self.picked.clone();
                    self.open(&picked);
                } else if id == "reset_all" {
                    self.editing = None;
                    self.confirming = true;
                    ui::dialog(ui::tree([
                        ui::row([ui::title("Reset all")]),
                        ui::row([ui::text("Are you sure you want to reset every folder icon?")]),
                        ui::dialog_buttons(Some(("cancel", "Cancel")), ("reset_all_yes", "Reset"), "danger"),
                    ]));
                } else if let Some(folder) = id.strip_prefix("open.") {
                    self.open(folder);
                } else if let Some(folder) = id.strip_prefix("remove.") {
                    self.remove(folder);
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
                    ui::toast("Reset every folder icon");
                }
            }
            Input::Widget { slot, id, value, .. } if slot == "dialog" => {
                let Some((folder, choice)) = self.editing.as_mut() else { return };
                match id.as_str() {
                    "icon" => choice.icon = value,
                    // Each keystroke comes: only a whole colour is kept.
                    "colour" => {
                        if let Some(colour) = ui::hex_colour(&value) {
                            choice.colour = colour;
                        } else if value.trim().is_empty() {
                            choice.colour.clear();
                        }
                    }
                    "save" | "reset" => {
                        let folder = folder.clone();
                        let choice = choice.clone();
                        let mut choices = self.choices();
                        let saved = id == "save" && !choice.is_empty();
                        let dropped = id == "save" && !choice.icon.trim().is_empty() && choice.icon().is_none();
                        if saved {
                            choices.insert(folder.clone(), choice);
                        } else {
                            choices.remove(&folder);
                        }
                        self.save(&choices);
                        self.editing = None;
                        ui::clear_slot("dialog");
                        self.apply();
                        self.page();
                        let name = self.name_of(&folder);
                        ui::toast(&if dropped {
                            format!("Saved {name}, but the icon is not a Discord CDN picture, so the rail does not show it")
                        } else if saved {
                            format!("Saved the icon of {name}")
                        } else {
                            format!("Reset the icon of {name}")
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

yapfast_plugin!(CustomFolderIcons);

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
    fn a_choice_with_nothing_the_rail_can_show_is_empty() {
        assert!(Choice::default().is_empty());
        assert!(Choice { icon: "https://x.test/a.png".into(), colour: "#12".into() }.is_empty());
        assert!(!Choice { colour: "#00ff00".into(), ..Choice::default() }.is_empty());
    }

    #[test]
    fn only_folders_with_an_id_are_listed() {
        let list = folders::read(&HostReturn::Ok(json!([
            { "folder": { "id": "7", "name": "Games" }, "servers": ["1"] },
            { "folder": { "name": "No id" }, "servers": ["2"] },
            { "servers": ["3"] },
        ])))
        .unwrap();
        let found = places(&list);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name.as_deref(), Some("Games"));
    }

    #[test]
    fn manifest_parses_and_the_page_names_every_setting() {
        let manifest: Value = yapfast_pdk::json::from_str(MANIFEST).expect("the manifest is JSON");
        assert!(manifest["settings"].is_array());
        assert!(kit::form::missing(MANIFEST, SECTIONS).is_empty());
    }
}
