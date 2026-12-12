//! Edit Users: change how people look, for this account's eyes only.
//!
//! Re-implemented from the behaviour of BetterDiscord's EditUsers and
//! Equicord's CustomUserColors (GPL-3.0); no code of either is used. Yapfast
//! asks the plugin once per (person, server) how someone looks, and the answer
//! is what its profile card draws.

use std::collections::BTreeMap;

use kit::{Host, IdentityRequest, Identify, Place, field, people, settings, ui};
use serde::{Deserialize, Serialize};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::wire::method;
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Edit {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub colour: String,
    #[serde(default)]
    pub avatar: String,
    #[serde(default)]
    pub banner: String,
    #[serde(default)]
    pub pronouns: String,
}

impl Edit {
    /// The identity answer: only what was set.
    pub fn answer(&self) -> Option<Value> {
        let mut out = yapfast_pdk::json::Map::new();
        if !self.name.trim().is_empty() {
            out.insert("display_name".into(), json!(ui::clip(self.name.trim(), 64)));
        }
        if let Some(colour) = kit::text::colour(&self.colour) {
            out.insert("name_colour".into(), json!(colour));
        }
        for (key, value) in [("avatar", &self.avatar), ("banner", &self.banner)] {
            if value.starts_with("https://") && value.len() <= 2048 {
                out.insert(key.into(), json!(value));
            }
        }
        if !self.pronouns.trim().is_empty() {
            out.insert("pronouns".into(), json!(ui::clip(self.pronouns.trim(), 64)));
        }
        (!out.is_empty()).then_some(Value::Object(out))
    }
}

/// The switch for each place Yapfast draws a person, as BetterDiscord's
/// "Change Users in".
const PLACES: [(Place, &str); 6] = [
    (Place::Message, "in_messages"),
    (Place::Mention, "in_mentions"),
    (Place::MemberList, "in_members"),
    (Place::Voice, "in_voice"),
    (Place::Typing, "in_typing"),
    (Place::Profile, "in_profile"),
];

/// The places switched on: `None` when all are (the answer then names none),
/// an empty list when none is.
pub fn chosen_places(on: impl Fn(&str) -> bool) -> Option<Vec<Place>> {
    let chosen: Vec<Place> = PLACES.iter().filter(|(_, key)| on(key)).map(|(place, _)| *place).collect();
    (chosen.len() != PLACES.len()).then_some(chosen)
}

/// Yapfast's tabs cell (the kit has no builder for it): one tab per
/// `(label, rows)`.
fn tabs<'a>(id: &str, pages: impl IntoIterator<Item = (&'a str, Vec<Value>)>) -> Value {
    let pages: Vec<Value> = pages.into_iter().map(|(label, rows)| json!({ "label": label, "rows": rows })).collect();
    json!({ "kind": "tabs", "id": id, "tabs": pages })
}

struct EditUsers {
    host: Host,
    /// Whom the open dialog edits, and what it holds so far.
    editing: Option<(String, Edit)>,
    /// The edited person's name and avatar, as `people.get` answered.
    who: Option<(String, String)>,
    /// The changed people, by name with their avatars (their edits are in
    /// storage `edits`); also offers people to edit.
    changed: people::Picker,
    /// Whether the dialog asks to reset everyone.
    confirming: bool,
}

impl Default for EditUsers {
    fn default() -> Self {
        EditUsers {
            host: Host::default(),
            editing: None,
            who: None,
            changed: people::Picker::named("changed")
                .labels(people::Labels {
                    list: "Changed Users".into(),
                    add: "Edit a person".into(),
                    empty_except: "Nobody changed yet. Pick someone below, or choose Local user settings in a person's menu.".into(),
                    ..people::Labels::default()
                })
                .fixed(false),
            confirming: false,
        }
    }
}

/// What an edit changes, for its row on the page.
fn summary(edit: &Edit) -> String {
    let mut parts = Vec::new();
    if !edit.name.trim().is_empty() {
        parts.push(format!("Name {}", ui::clip(edit.name.trim(), 32)));
    }
    if let Some(colour) = ui::hex_colour(&edit.colour) {
        parts.push(colour);
    }
    for (what, value) in [("avatar", &edit.avatar), ("banner", &edit.banner)] {
        if !value.is_empty() {
            parts.push(what.to_owned());
        }
    }
    if !edit.pronouns.trim().is_empty() {
        parts.push(ui::clip(edit.pronouns.trim(), 24));
    }
    parts.join(" \u{b7} ")
}

impl EditUsers {
    fn edits(&self) -> BTreeMap<String, Edit> {
        let mut all: BTreeMap<String, Edit> = self.host.get("edits").unwrap_or_default();
        // The old typed list, until its rows have moved into `edits`.
        let moved = self.host.get::<bool>(&settings::marker("people", "people_rows")).unwrap_or(false);
        for row in if moved { Vec::new() } else { self.host.rows("people") } {
            let id = field(&row, "id");
            if id.is_empty() {
                continue;
            }
            all.insert(id, Edit {
                name: field(&row, "name"),
                colour: field(&row, "colour"),
                avatar: field(&row, "avatar"),
                banner: field(&row, "banner"),
                pronouns: field(&row, "pronouns"),
            });
        }
        all
    }

    /// EditUsers' "Local user settings" window: the person's name under the
    /// header, a User tab and a Name Color tab, and Save.
    fn draw_dialog(&self) {
        let Some((person, edit)) = &self.editing else { return };
        // Their name as people.get gave it, else as the picker listed it; never
        // a bare id (the original's sub-title and placeholder are the name).
        let placeholder = format!("User {person}");
        let known = self.who.as_ref().map(|(name, _)| name.clone()).or_else(|| {
            self.changed.people.people.iter().find(|listed| &listed.id == person).map(|listed| listed.name.clone()).filter(|name| !name.is_empty() && *name != placeholder)
        });
        let name = known.clone().unwrap_or_else(|| "Their name".to_owned());
        let avatar = self.who.as_ref().map(|(_, avatar)| avatar.as_str()).filter(|avatar| !avatar.is_empty()).unwrap_or("https://…");
        // Each field under its small title (Discord's H5 form title), its
        // placeholder what Discord shows now, as the original's.
        let mut user = ui::group("Local Username", [ui::row([ui::input("name", &ui::clip(&name, 64), &edit.name)])]);
        user.extend(ui::group("Avatar", [ui::row([ui::input("avatar", &ui::clip(avatar, 64), &edit.avatar)])]));
        user.extend(ui::group("Banner", [ui::row([ui::input("banner", "https://…", &edit.banner)])]));
        user.extend(ui::group("Pronouns", [ui::row([ui::input("pronouns", "", &edit.pronouns)])]));
        let colour = ui::group("Name Color", [ui::row([ui::color("colour", &edit.colour)])]);
        let mut rows = vec![ui::row([ui::title("Local user settings")])];
        if let Some(known) = &known {
            rows.push(ui::row([ui::muted(known)]));
        }
        rows.push(ui::row([tabs("tab", [("User", user), ("Name Color", colour)])]));
        rows.push(ui::end_buttons([ui::danger("reset", "Reset user"), ui::primary("save", "Save")]));
        ui::dialog(ui::tree(rows));
    }

    /// `people.get`'s answer: the name and avatar the dialog shows.
    fn person_answered(&mut self, answer: &HostReturn) {
        let HostReturn::Ok(person) = answer else { return };
        if person.is_null() {
            return;
        }
        let name = person["display_name"].as_str().filter(|name| !name.is_empty()).or(person["name"].as_str()).unwrap_or_default();
        if name.is_empty() {
            return;
        }
        let avatar = person["avatar"].as_str().filter(|avatar| avatar.starts_with("https://")).unwrap_or_default();
        self.who = Some((name.to_owned(), avatar.to_owned()));
    }
}

impl EditUsers {
    /// The plugin's page: where it changes people (Equicord's setting, BetterDiscord's Change Users in), then
    /// BetterDiscord's Changed Users, each a row with Edit and Remove, with
    /// Reset all; then a person to edit.
    fn draw_page(&self) {
        let edits = self.edits();
        let mut rows = vec![
            ui::row([ui::settings_form(&["servers", "dms"])]),
            ui::row([ui::caption("Change users in")]),
            ui::row([ui::settings_form(&["in_messages", "in_mentions", "in_members", "in_voice", "in_typing", "in_profile"])]),
        ];
        let listed = &self.changed.people.people;
        let caption = if listed.is_empty() { "Changed Users".to_owned() } else { format!("Changed Users \u{b7} {}", listed.len()) };
        rows.push(ui::row([ui::caption(&caption)]));
        if listed.is_empty() {
            rows.push(ui::row([ui::muted(&self.changed.labels.empty_except)]));
        }
        for (index, person) in listed.iter().enumerate() {
            let sub = edits.get(&person.id).map(summary).unwrap_or_default();
            rows.push(ui::row([ui::list_row(&person.avatar, &person.name, &sub, true, [
                ui::ghost(&format!("open.{index}"), "Edit"),
                ui::ghost(&format!("changed.remove.{index}"), "Remove"),
            ])]));
        }
        // The picker's own rows after its list: the search, the pick and Add.
        let skip = 1 + listed.len().max(1);
        rows.extend(self.changed.rows("").into_iter().skip(skip));
        if !listed.is_empty() {
            rows.push(ui::row([ui::setting("Reset all", "Every changed user goes back to how Discord shows them.", ui::small(ui::secondary("reset_all", "Reset")))]));
        }
        ui::set_slot("settings.page", ui::tree(rows));
    }

    /// Once: the old typed list's rows join `edits`; then the picker lists
    /// exactly the people who have an edit.
    fn settle(&mut self) {
        settings::migrate(&mut self.host, "people", "people_rows", Some);
        let mut all: BTreeMap<String, Edit> = self.host.get("edits").unwrap_or_default();
        if let Some(Value::Array(rows)) = self.host.get::<Value>("people_rows") {
            for row in &rows {
                let id = row["id"].as_str().unwrap_or_default().trim();
                if id.is_empty() {
                    continue;
                }
                let text = |key: &str| row[key].as_str().unwrap_or_default().to_owned();
                let edit = Edit { name: text("name"), colour: text("colour"), avatar: text("avatar"), banner: text("banner"), pronouns: text("pronouns") };
                if edit.answer().is_some() {
                    // The list's rows won over the menu's edits before: they still do.
                    all.insert(id.to_owned(), edit);
                }
            }
            self.host.put("edits", &all);
            self.host.put("people_rows", &Value::Null);
        }
        let all = self.edits();
        let before = self.changed.people.clone();
        self.changed.people.people.retain(|person| all.contains_key(&person.id));
        for id in all.keys() {
            if !self.changed.listed(id) {
                self.changed.people.people.push(people::Person { id: id.clone(), name: format!("User {id}"), ..Default::default() });
            }
        }
        if self.changed.people != before {
            let list = self.changed.people.clone();
            self.host.put("changed", &list);
        }
    }

    /// The Local user settings window for `person`.
    fn open(&mut self, person: String) {
        let edit = self.edits().get(&person).cloned().unwrap_or_default();
        self.who = None;
        self.confirming = false;
        if let Some(answer) = self.host.ask(method::PEOPLE_GET, json!({ "person": person }), "person") {
            self.person_answered(&answer);
        }
        self.editing = Some((person, edit));
        self.draw_dialog();
    }

    /// A saved or reset person: listed or not, with the name and avatar
    /// `people.get` gave.
    fn relist(&mut self, person: &str, saved: bool) {
        if !saved {
            self.changed.remove(&mut self.host, person);
            return;
        }
        let (name, avatar) = self.who.clone().unwrap_or_default();
        match self.changed.people.people.iter_mut().find(|listed| listed.id == person) {
            Some(listed) => {
                if !name.is_empty() {
                    listed.name = name;
                }
                if !avatar.is_empty() {
                    listed.avatar = avatar;
                }
            }
            None => self.changed.people.people.push(people::Person { id: person.to_owned(), name: if name.is_empty() { format!("User {person}") } else { name }, avatar, ..Default::default() }),
        }
        let list = self.changed.people.clone();
        self.host.put("changed", &list);
    }

    fn reset_all(&mut self) {
        self.host.put("edits", &BTreeMap::<String, Edit>::new());
        self.changed.people.people.clear();
        let list = self.changed.people.clone();
        self.host.put("changed", &list);
        kit::refresh_identity(None);
        ui::toast("Reset every changed user");
    }
}

impl Identify for EditUsers {
    fn identity(&mut self, request: IdentityRequest) -> Option<Value> {
        if request.server.is_some() && !self.host.boolean("servers") {
            return None;
        }
        if request.server.is_none() && !self.host.boolean("dms") {
            return None;
        }
        let places = chosen_places(|key| self.host.boolean(key));
        if places.as_ref().is_some_and(Vec::is_empty) {
            return None;
        }
        let mut answer = self.edits().get(&request.person).and_then(Edit::answer)?;
        if let Some(places) = places {
            answer["places"] = json!(places.iter().map(|place| place.name()).collect::<Vec<_>>());
        }
        Some(answer)
    }
}

impl Plugin for EditUsers {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.changed.load(&self.host);
        self.settle();
        self.draw_page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            self.draw_page();
        }
        for (tag, answer) in &answers.replies {
            if self.changed.answered(tag, answer) {
                self.draw_page();
            } else if tag == "person" && self.editing.is_some() {
                self.person_answered(answer);
                self.draw_dialog();
            }
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } if action == "edit" => self.open(target),
            Input::Widget { slot, id, value, .. } if slot == "settings.page" => {
                if id == "#opened" {
                    self.changed.refresh(&mut self.host);
                    self.draw_page();
                } else if id == "reset_all" {
                    // As BetterDiscord: asked first.
                    self.editing = None;
                    self.confirming = true;
                    ui::dialog(ui::tree([
                        ui::row([ui::title("Reset all")]),
                        ui::row([ui::text("Are you sure you want to reset all Users?")]),
                        ui::dialog_buttons(Some(("cancel", "Cancel")), ("reset_all_yes", "Reset"), "danger"),
                    ]));
                } else if let Some(index) = id.strip_prefix("open.").and_then(|index| index.parse::<usize>().ok()) {
                    if let Some(person) = self.changed.people.people.get(index).map(|person| person.id.clone()) {
                        self.open(person);
                    }
                } else {
                    let before: Vec<String> = self.changed.people.people.iter().map(|person| person.id.clone()).collect();
                    if self.changed.input(&mut self.host, &id, &value) {
                        let now: Vec<String> = self.changed.people.people.iter().map(|person| person.id.clone()).collect();
                        if let Some(added) = now.iter().find(|id| !before.contains(id)).cloned() {
                            // Listed once saved: the window opens for them.
                            self.changed.remove(&mut self.host, &added);
                            self.open(added);
                        } else {
                            let mut all: BTreeMap<String, Edit> = self.host.get("edits").unwrap_or_default();
                            all.retain(|person, _| now.contains(person));
                            self.host.put("edits", &all);
                            kit::refresh_identity(None);
                        }
                        self.draw_page();
                    } else if self.changed.take_redraw() {
                        self.draw_page();
                    }
                }
            }
            Input::Widget { slot, id, .. } if slot == "dialog" && self.confirming => {
                self.confirming = false;
                ui::clear_slot("dialog");
                if id == "reset_all_yes" {
                    self.reset_all();
                    self.draw_page();
                }
            }
            Input::Widget { slot, id, value, .. } if slot == "dialog" => {
                let Some((person, edit)) = self.editing.as_mut() else { return };
                match id.as_str() {
                    "name" => edit.name = value,
                    // Each keystroke comes: only a whole colour is kept.
                    "colour" => {
                        if let Some(colour) = ui::hex_colour(&value) {
                            edit.colour = colour;
                        } else if value.trim().is_empty() {
                            edit.colour.clear();
                        }
                    }
                    "avatar" => edit.avatar = value,
                    "banner" => edit.banner = value,
                    "pronouns" => edit.pronouns = value,
                    "save" | "reset" => {
                        let person = person.clone();
                        let mut all: BTreeMap<String, Edit> = self.host.get("edits").unwrap_or_default();
                        let saved = id == "save" && edit.answer().is_some();
                        if saved {
                            all.insert(person.clone(), edit.clone());
                        } else {
                            all.remove(&person);
                        }
                        self.host.put("edits", &all);
                        self.editing = None;
                        ui::clear_slot("dialog");
                        self.relist(&person, saved);
                        self.draw_page();
                        let name = self.who.take().map(|(name, _)| name).unwrap_or_else(|| "them".to_owned());
                        ui::toast(&if saved {
                            format!("Saved {name}'s Local user settings: they show the next time their profile opens")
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

yapfast_plugin!(EditUsers);
kit::export!(identity: EditUsers);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_set_is_answered() {
        assert_eq!(Edit::default().answer(), None);
        let edit = Edit { name: " Ada ".into(), colour: "#f80".into(), avatar: "http://x".into(), ..Edit::default() };
        assert_eq!(edit.answer().unwrap(), json!({ "display_name": "Ada", "name_colour": 0xff8800 }));
    }
}
