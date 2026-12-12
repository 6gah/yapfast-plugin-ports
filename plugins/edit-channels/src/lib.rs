//! Edit Channels: change how channels, categories and DMs read in the sidebar, for this account's eyes only.
//!
//! Re-implemented from the behaviour of BetterDiscord's EditChannels (DevilBro); no code of it is used. Yapfast lets a
//! plugin show another name for a row of the channel list (`ui.mark_row` `name`, host-r19), a category's by its id,
//! and a mark after it; the plugin keeps the edits itself and swaps a channel's mention for its new name under messages.

use std::collections::{BTreeMap, HashMap, HashSet};

use kit::look::BadgeLook;
use kit::rows::{self, RowMark};
use kit::{Decorate, DecorateRequest, Decoration, Host, MemberBadge, TextSwap, form, ui};
use serde::{Deserialize, Serialize};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const SECTIONS: &[(&str, &[&str])] = &[("Look", &["change_channel_icon", "add_original_tooltip"]), ("Change channels in", &["channel_list", "mentions"])];

/// What one channel, category or DM is changed to; empty fields are left as Discord has them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Edit {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub colour: String,
    /// On a category: its colour is the colour of its channels that have none of their own.
    #[serde(default)]
    pub inherit: bool,
}

impl Edit {
    pub fn name(&self) -> Option<String> {
        let name = self.name.trim();
        (!name.is_empty()).then(|| ui::clip(name, RowMark::NAME_CHARS))
    }

    pub fn colour(&self) -> Option<String> {
        kit::own_colour(&self.colour)
    }

    /// Whether it changes anything.
    pub fn is_empty(&self) -> bool {
        self.name().is_none() && self.colour().is_none() && !self.inherit
    }

    /// What the edit changes, for its row on the page.
    pub fn summary(&self) -> String {
        let mut parts = Vec::new();
        if let Some(name) = self.name() {
            parts.push(format!("Name {}", ui::clip(&name, 32)));
        }
        if let Some(colour) = self.colour() {
            parts.push(colour);
        }
        if self.inherit {
            parts.push("colours its channels".to_owned());
        }
        parts.join(" \u{b7} ")
    }
}

/// One row of the sidebar an edit can be about.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub category: bool,
    /// For a channel: the category it is listed under.
    pub parent: Option<String>,
    /// Where it is, for the page's picker ("Lantern", "Direct messages").
    pub place: String,
}

/// What the settings ask for.
#[derive(Clone, Copy, Debug)]
pub struct Opts {
    pub list: bool,
    /// The # mark in the colour after the name (the original's Change Color of Channel Icon).
    pub colour: bool,
    /// The name itself in the colour, and a category's heading (ui.mark_row colour, host-r20).
    pub name_colour: bool,
    pub tooltip: bool,
}

/// The marks the edits ask for: a rename, the colour on the name (and a category's heading) and as a mark after the
/// name, and the original name as a tooltip.
pub fn plan(edits: &BTreeMap<String, Edit>, items: &[Item], opts: Opts) -> Vec<RowMark> {
    if !opts.list {
        return Vec::new();
    }
    let mut marks = Vec::new();
    for item in items {
        let edit = edits.get(&item.id).filter(|edit| !edit.is_empty());
        let inherited = item.parent.as_ref().and_then(|parent| edits.get(parent)).filter(|category| category.inherit).and_then(Edit::colour);
        let colour = edit.and_then(Edit::colour).or(inherited);
        let name = edit.and_then(Edit::name);
        if name.is_none() && (colour.is_none() || (item.category && !opts.name_colour)) {
            continue;
        }
        let mut mark = RowMark::room(&item.id);
        if let Some(name) = &name {
            mark = mark.name(name);
            if opts.tooltip && *name != item.name && !item.name.is_empty() {
                mark = mark.tooltip(&format!("Originally {}", item.name));
            }
        }
        if let (true, Some(colour)) = (opts.name_colour, &colour) {
            mark = mark.colour(colour);
        }
        if let (true, Some(colour), false) = (opts.colour, &colour, item.category) {
            mark = mark.badge(MemberBadge::new("", "normal").icon("hash").colour(colour).look(BadgeLook::Plain));
        }
        marks.push(mark);
    }
    marks
}

/// The `<#id>` mentions of a message's text, each with the channel number.
pub fn mention_ids(text: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("<#") {
        rest = &rest[at + 2..];
        if let Some(end) = rest.find('>') {
            let id = &rest[..end];
            if !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()) && !found.contains(&id) {
                found.push(id);
            }
            rest = &rest[end..];
        }
    }
    found
}

/// A name as plain words in markdown: its own marks do not format the sentence.
pub fn plain(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if "\\*_~`|>[]()#".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// `<#id>` shown as the channel's new name, for each mentioned channel that has one.
pub fn swaps(body_raw: &str, names: &HashMap<String, String>) -> Vec<TextSwap> {
    mention_ids(body_raw)
        .into_iter()
        .filter_map(|id| Some(TextSwap::new(format!("<#{id}>"), format!("#{}", plain(names.get(id)?)))))
        .take(TextSwap::MAX)
        .collect()
}

fn channel_number(room: &str) -> &str {
    room.rsplit(':').next().unwrap_or(room)
}

/// A widget id takes no `@`: a room id as its last part, and which kind of row it was.
fn widget_id(item: &str) -> String {
    item.replace('@', "_")
}

#[derive(Default)]
struct Edits {
    host: Host,
    items: Vec<Item>,
    /// Whom the open window edits, and what it holds so far.
    editing: Option<(String, Edit)>,
    confirming: bool,
    marked: HashSet<String>,
    picked: String,
    page_open: bool,
}

impl Edits {
    fn edits(&self) -> BTreeMap<String, Edit> {
        self.host.get("edits").unwrap_or_default()
    }

    fn save(&mut self, edits: &BTreeMap<String, Edit>) {
        self.host.put("edits", edits);
    }

    fn item(&self, id: &str) -> Option<&Item> {
        self.items.iter().find(|item| item.id == id)
    }

    fn name_of(&self, id: &str) -> String {
        self.item(id).map(|item| item.name.clone()).filter(|name| !name.is_empty()).unwrap_or_else(|| "The channel".to_owned())
    }

    fn opts(&self) -> Opts {
        Opts {
            list: self.host.boolean("channel_list"),
            colour: self.host.boolean("change_channel_icon"),
            name_colour: self.host.boolean("change_channel_name"),
            tooltip: self.host.boolean("add_original_tooltip"),
        }
    }

    /// The sidebar's channels, its categories and its DMs.
    fn list(&mut self) {
        let HostReturn::Ok(Value::Array(list)) = kit::request::Request::new(method::ROOMS_LIST, json!({})).call() else { return };
        let servers: HashMap<String, String> = match kit::request::Request::new(method::SERVERS_LIST, json!({})).call() {
            HostReturn::Ok(Value::Array(list)) => list.iter().filter_map(|s| Some((s["id"].as_str()?.to_owned(), s["name"].as_str()?.to_owned()))).collect(),
            _ => HashMap::new(),
        };
        let mut items: Vec<Item> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        for room in &list {
            let (Some(id), Some(name)) = (room["id"].as_str(), room["name"].as_str()) else { continue };
            let direct = room["dm"].as_bool().unwrap_or(false);
            items.push(Item {
                id: id.to_owned(),
                name: name.to_owned(),
                category: false,
                parent: room["category_id"].as_str().map(str::to_owned),
                place: if direct { "Direct messages".to_owned() } else { room["server"].as_str().and_then(|id| servers.get(id)).cloned().unwrap_or_else(|| "A server".to_owned()) },
            });
            if let (Some(category), Some(label)) = (room["category_id"].as_str(), room["category_name"].as_str())
                && seen.insert(category.to_owned())
            {
                items.push(Item { id: category.to_owned(), name: label.to_owned(), category: true, parent: None, place: "Category".to_owned() });
            }
        }
        self.items = items;
    }

    /// Puts the marks on the list; takes back the ones no longer wanted.
    fn apply(&mut self) {
        let edits = self.edits();
        let marks = plan(&edits, &self.items, self.opts());
        let mut now = HashSet::new();
        for mark in &marks {
            if mark.send() {
                if let Some(id) = mark.request().payload["room"].as_str() {
                    now.insert(id.to_owned());
                }
            }
        }
        for id in std::mem::take(&mut self.marked) {
            if !now.contains(&id) {
                rows::clear(Some(&id)).done();
            }
        }
        self.marked = now;
        kit::redecorate();
    }

    fn label_of(&self, item: &Item) -> String {
        let same = self.items.iter().filter(|other| other.name == item.name && other.category == item.category).count() > 1;
        let kind = if item.category { "Category" } else { "" };
        match (same, kind.is_empty()) {
            (true, _) => format!("{} \u{b7} {}", item.name, item.place),
            (false, true) => item.name.clone(),
            (false, false) => format!("{} \u{b7} {kind}", item.name),
        }
    }

    fn page(&self) {
        let edits = self.edits();
        let mut rows = vec![ui::row([ui::muted("Changes are on this computer only. The new name shows in the sidebar and where the channel is mentioned.")])];
        rows.extend(form::sections(SECTIONS));
        let changed: Vec<(&String, &Edit)> = edits.iter().filter(|(_, edit)| !edit.is_empty()).collect();
        let caption = if changed.is_empty() { "Changed Channels".to_owned() } else { format!("Changed Channels \u{b7} {}", changed.len()) };
        rows.push(ui::row([ui::caption(&caption)]));
        if changed.is_empty() {
            rows.push(ui::row([ui::empty_state("pencil", "No channel changed yet", "Pick one below, or right-click a channel and choose Local channel settings.")]));
        }
        for (id, edit) in &changed {
            let name = self.item(id).map(|item| self.label_of(item)).unwrap_or_else(|| format!("Channel {}", channel_number(id)));
            let wid = widget_id(id);
            rows.push(ui::row([ui::list_row("", &name, &edit.summary(), false, [ui::small(ui::ghost(&format!("open.{wid}"), "Edit")), ui::small(ui::ghost(&format!("remove.{wid}"), "Remove"))])]));
        }
        if !self.items.is_empty() {
            let options: Vec<(String, String)> = self.items.iter().map(|item| (self.label_of(item), String::new())).collect();
            let value = self.item(&self.picked).map(|item| self.label_of(item)).unwrap_or_default();
            rows.push(ui::row([ui::caption("Edit a channel")]));
            rows.push(ui::row([ui::picker_with_icons("pick", "Channel, category or DM", &options, &value), ui::primary("edit_picked", "Edit")]));
        }
        if !changed.is_empty() {
            rows.push(ui::row([ui::setting("Reset all", "Every changed channel goes back to how Discord shows it.", ui::small(ui::danger("reset_all", "Reset")))]));
        }
        ui::set_slot("settings.page", ui::tree(rows));
    }

    /// The window: the name over the header, a name field, a colour and, on a category, whether it colours its channels.
    fn dialog(&self) {
        let Some((id, edit)) = &self.editing else { return };
        let original = self.name_of(id);
        let category = self.item(id).is_some_and(|item| item.category) || self.category_target(id);
        let mut rows = vec![ui::row([ui::title(if category { "Local category settings" } else { "Local channel settings" })]), ui::row([ui::muted(&original)])];
        rows.extend(ui::group(if category { "Category Name" } else { "Channel Name" }, [ui::row([ui::input("name", &ui::clip(&original, 64), &edit.name)])]));
        rows.extend(ui::group("Colour", [ui::row([ui::color("colour", &edit.colour)]), ui::row([ui::muted("The name in this colour in the list, and a # mark after it.")])]));
        if category {
            rows.push(ui::row([ui::toggle("inherit", "Colour its channels the same", edit.inherit)]));
            rows.push(ui::row([ui::muted("A channel with no colour of its own takes this one.")]));
        }
        rows.push(ui::end_buttons([ui::danger("reset", "Reset"), ui::primary("save", "Save")]));
        ui::dialog(ui::tree(rows));
    }

    /// A menu's category target is a `discord:<server>:<id>` the list may not hold yet.
    fn category_target(&self, id: &str) -> bool {
        self.items.iter().any(|item| item.category && item.id == id)
    }

    fn open(&mut self, id: &str, category: bool) {
        if id.is_empty() {
            return;
        }
        self.confirming = false;
        if self.item(id).is_none() {
            self.list();
        }
        if self.item(id).is_none() {
            // A row the sidebar list doesn't hold (a category before it was listed, a thread): ask for it.
            if let HostReturn::Ok(room) = kit::request::Request::new(method::ROOMS_GET, json!({ "room": id })).call() {
                let name = room["name"].as_str().unwrap_or_default().to_owned();
                self.items.push(Item { id: id.to_owned(), name, category: category || room["category"].as_bool().unwrap_or(false), parent: room["category_id"].as_str().map(str::to_owned), place: String::new() });
            }
        }
        let edit = self.edits().get(id).cloned().unwrap_or_default();
        self.editing = Some((id.to_owned(), edit));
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

    fn id_of_widget(&self, wid: &str) -> Option<String> {
        self.items.iter().map(|item| item.id.clone()).chain(self.edits().into_keys()).find(|id| widget_id(id) == wid)
    }
}

impl Decorate for Edits {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        if !self.host.boolean("mentions") || !request.body_raw.contains("<#") {
            return None;
        }
        let names: HashMap<String, String> = self
            .edits()
            .into_iter()
            .filter(|(_, edit)| edit.name().is_some())
            .map(|(id, edit)| (channel_number(&id).to_owned(), edit.name().unwrap_or_default()))
            .collect();
        let replace = swaps(&request.body_raw, &names);
        Decoration { replace, ..Decoration::default() }.into_answer()
    }
}

impl Plugin for Edits {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        self.list();
        self.apply();
        self.page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        if self.host.absorb(ctx).touched() {
            self.apply();
            self.page();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, _event: Event) -> Result<()> {
        // The sidebar lists another server's channels: name those too.
        self.list();
        self.apply();
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } => {
                let category = self.category_target(&target);
                match action.as_str() {
                    "edit" => self.open(&target, category),
                    "reset" => {
                        if self.remove(&target) {
                            self.redraw();
                            ui::toast(&format!("Reset {}", self.name_of(&target)));
                        } else {
                            ui::toast("Nothing to reset here");
                        }
                    }
                    _ => {}
                }
            }
            Input::Widget { slot, id, value, .. } if slot == "settings.page" => {
                if id == "#opened" {
                    self.page_open = true;
                    self.list();
                    self.page();
                } else if id == "pick" {
                    self.picked = self.items.iter().find(|item| self.label_of(item) == value).map(|item| item.id.clone()).unwrap_or_default();
                } else if id == "edit_picked" {
                    let picked = self.picked.clone();
                    let category = self.item(&picked).is_some_and(|item| item.category);
                    self.open(&picked, category);
                } else if id == "reset_all" {
                    self.editing = None;
                    self.confirming = true;
                    ui::dialog(ui::tree([
                        ui::row([ui::title("Reset all")]),
                        ui::row([ui::text("Are you sure you want to reset all Channels?")]),
                        ui::dialog_buttons(Some(("cancel", "Cancel")), ("reset_all_yes", "Reset"), "danger"),
                    ]));
                } else if let Some(wid) = id.strip_prefix("open.") {
                    if let Some(room) = self.id_of_widget(wid) {
                        let category = self.item(&room).is_some_and(|item| item.category);
                        self.open(&room, category);
                    }
                } else if let Some(wid) = id.strip_prefix("remove.") {
                    if let Some(room) = self.id_of_widget(wid) {
                        self.remove(&room);
                    }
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
                    ui::toast("Reset every changed channel");
                }
            }
            Input::Widget { slot, id, value, .. } if slot == "dialog" => {
                let Some((room, edit)) = self.editing.as_mut() else { return };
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
                    "inherit" => {
                        edit.inherit = !edit.inherit;
                        self.dialog();
                    }
                    "save" | "reset" => {
                        let (room, edit) = (room.clone(), edit.clone());
                        let mut edits = self.edits();
                        let saved = id == "save" && !edit.is_empty();
                        if saved {
                            edits.insert(room.clone(), edit);
                        } else {
                            edits.remove(&room);
                        }
                        self.save(&edits);
                        self.editing = None;
                        ui::clear_slot("dialog");
                        self.apply();
                        self.page();
                        let name = self.name_of(&room);
                        ui::toast(&if saved { format!("Saved {name}'s Local channel settings") } else { format!("Reset {name}") });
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

yapfast_plugin!(Edits);
kit::export!(decorate: Edits);

#[cfg(test)]
mod tests {
    use super::*;

    const OPTS: Opts = Opts { list: true, colour: true, name_colour: true, tooltip: true };

    fn channel(id: &str, name: &str, parent: Option<&str>) -> Item {
        Item { id: id.into(), name: name.into(), category: false, parent: parent.map(str::to_owned), place: "Lantern".into() }
    }

    fn category(id: &str, name: &str) -> Item {
        Item { id: id.into(), name: name.into(), category: true, parent: None, place: "Category".into() }
    }

    #[test]
    fn manifest_parses() {
        let manifest: Value = yapfast_pdk::json::from_str(super::MANIFEST).expect("the manifest is JSON");
        assert!(manifest["settings"].is_array());
    }

    #[test]
    fn a_rename_and_a_colour_become_one_mark_with_the_original_as_a_tooltip() {
        let edits: BTreeMap<String, Edit> = [("discord:1:10".to_owned(), Edit { name: " the den ".into(), colour: "#00ff00".into(), inherit: false })].into();
        let items = [channel("discord:1:10", "general", None), channel("discord:1:11", "random", None)];
        let marks = plan(&edits, &items, OPTS);
        assert_eq!(marks.len(), 1);
        let mark = marks[0].request().payload;
        assert_eq!(mark["room"], "discord:1:10");
        assert_eq!(mark["name"], "the den");
        assert_eq!(mark["tooltip"], "Originally general");
        assert_eq!(mark["badges"][0]["colour"], "#00ff00");
        assert_eq!(mark["colour"], "#00ff00");
        let quiet = plan(&edits, &items, Opts { colour: false, name_colour: false, tooltip: false, ..OPTS })[0].request().payload;
        assert!(quiet.get("badges").is_none() && quiet.get("tooltip").is_none() && quiet.get("colour").is_none());
        assert!(plan(&edits, &items, Opts { list: false, ..OPTS }).is_empty());
    }

    #[test]
    fn a_category_renames_by_its_id_and_colours_its_channels() {
        let edits: BTreeMap<String, Edit> = [
            ("discord:1:9".to_owned(), Edit { name: "Text".into(), colour: "#ff0000".into(), inherit: true }),
            ("discord:1:11".to_owned(), Edit { colour: "#0000ff".into(), ..Edit::default() }),
        ]
        .into();
        let items = [category("discord:1:9", "TEXT"), channel("discord:1:10", "general", Some("discord:1:9")), channel("discord:1:11", "random", Some("discord:1:9"))];
        let marks: Vec<Value> = plan(&edits, &items, OPTS).iter().map(|m| m.request().payload).collect();
        assert_eq!(marks.len(), 3);
        assert_eq!(marks[0]["name"], "Text");
        assert!(marks[0].get("badges").is_none(), "a category row carries no mark");
        assert!(marks[1].get("name").is_none() && marks[1]["badges"][0]["colour"] == "#ff0000", "inherited: {}", marks[1]);
        assert_eq!(marks[2]["badges"][0]["colour"], "#0000ff", "its own colour wins");
    }

    #[test]
    fn mentions_read_with_the_new_name_and_markdown_stays_plain() {
        let names: HashMap<String, String> = [("10".to_owned(), "the *den*".to_owned())].into();
        let swaps = swaps("meet in <#10> or <#11> <#10>", &names);
        assert_eq!(swaps.len(), 1);
        assert_eq!(swaps[0].from, "<#10>");
        assert_eq!(swaps[0].to, "#the \\*den\\*");
        assert_eq!(mention_ids("<#1><#x> <#22>"), ["1", "22"]);
    }

    #[test]
    fn an_edit_with_nothing_in_it_is_empty() {
        assert!(Edit::default().is_empty());
        assert!(Edit { colour: "#12".into(), name: "  ".into(), inherit: false }.is_empty());
        assert!(!Edit { inherit: true, ..Edit::default() }.is_empty());
        assert_eq!(widget_id("discord:@me:5"), "discord:_me:5");
    }
}
