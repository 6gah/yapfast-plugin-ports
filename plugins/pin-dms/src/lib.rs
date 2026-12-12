//! Pin DMs: pinned conversations in named, coloured categories at the top of the DM list.
//!
//! Re-implemented from the behaviour of PinDMs by Vendicated and Aria (Vencord, Equicord, GPL-3.0-or-later) and by
//! DevilBro (BetterDiscord); no code of it is used. Yapfast lets a plugin sort a DM's row (`ui.mark_row` `order`,
//! host-r19), group it under a section heading of the category's name on the DM home (`ui.mark_row` `section`,
//! host-r20, the heading drawn in the category's colour with `section_colour`) and mark it with badges, a tooltip,
//! buttons and `hidden`; a count and the unread mentions are badges on the DMs, and a fold hides the rest of the
//! category.

use std::collections::{HashMap, HashSet};

use kit::look::BadgeLook;
use kit::rows::{self, RowMark, RowPress};
use kit::{Host, MemberBadge, form, ui};
use serde::{Deserialize, Serialize};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const SECTIONS: &[(&str, &[&str])] = &[
    ("Order", &["pin_order", "new_pin_position"]),
    ("On a pinned DM", &["headings", "show_category", "badge_look", "channel_amount", "unread_amount", "unpin_button", "fold_button"]),
    ("The other DMs", &["can_collapse_dm_section", "dm_section_collapsed", "group_category", "group_category_name"]),
    ("Loading", &["fetch_recent"]),
];
/// Where a category's rows start in the order, so each category's DMs stay together.
const BAND: i32 = 1000;
const FIRST: usize = 25;
const BATCH: usize = 5;
const GAP_MS: u64 = 3_000;
/// The grey of a category nobody coloured (the original's default colour).
pub const DEFAULT_COLOUR: &str = "#99aab5"; // ytheme-ok the original's default for a category colour the person never picked
const AUTO_GROUPS: &str = "auto:groups";

/// One category of pinned DMs.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Category {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub colour: String,
    #[serde(default)]
    pub collapsed: bool,
    /// Room ids, in the order they were pinned or moved to.
    #[serde(default)]
    pub dms: Vec<String>,
}

/// The DMs the sidebar lists, as `rooms.list` names them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Dm {
    pub id: String,
    pub name: String,
    pub group: bool,
    pub mentions: u64,
}

/// What the settings ask for.
#[derive(Clone, Debug, PartialEq)]
pub struct Opts {
    pub last_message: bool,
    pub show_category: bool,
    pub amount: bool,
    pub unread: bool,
    pub unpin_button: bool,
    pub fold_button: bool,
    pub look: BadgeLook,
    pub fold_rest: bool,
    pub groups: Option<String>,
    /// Each category as a section heading on the DM home (host-r20).
    pub headings: bool,
}

impl Default for Opts {
    fn default() -> Self {
        Opts { last_message: true, show_category: true, amount: true, unread: true, unpin_button: true, fold_button: true, look: BadgeLook::Tint, fold_rest: false, groups: None, headings: true }
    }
}

pub fn is_dm(room: &str) -> bool {
    room.starts_with("discord:@me:")
}

/// A DM's room id as a widget id may carry it (an id takes no `@`): its channel number.
pub fn short(room: &str) -> &str {
    room.rsplit(':').next().unwrap_or(room)
}

/// The room a widget id's channel number names.
pub fn room_of(short: &str) -> String {
    format!("discord:@me:{short}")
}

pub fn next_id(categories: &[Category]) -> String {
    let top = categories.iter().filter_map(|c| c.id.strip_prefix('c')?.parse::<u64>().ok()).max().unwrap_or(0);
    format!("c{}", top + 1)
}

pub fn category_of(categories: &[Category], room: &str) -> Option<usize> {
    categories.iter().position(|c| c.dms.iter().any(|d| d == room))
}

/// Pins `room` into `category`, to the end or the start of its order, taking it out of any other.
pub fn pin(categories: &mut [Category], room: &str, category: &str, top: bool) -> bool {
    if !categories.iter().any(|c| c.id == category) {
        return false;
    }
    unpin(categories, room);
    let Some(target) = categories.iter_mut().find(|c| c.id == category) else { return false };
    if top {
        target.dms.insert(0, room.to_owned());
    } else {
        target.dms.push(room.to_owned());
    }
    target.collapsed = false;
    true
}

pub fn unpin(categories: &mut [Category], room: &str) -> bool {
    let mut had = false;
    for category in categories.iter_mut() {
        let before = category.dms.len();
        category.dms.retain(|d| d != room);
        had |= category.dms.len() != before;
    }
    had
}

/// Moves a pinned DM one place up (-1) or down (1) within its category's own order.
pub fn move_dm(categories: &mut [Category], room: &str, step: i32) -> bool {
    let Some(category) = categories.iter_mut().find(|c| c.dms.iter().any(|d| d == room)) else { return false };
    let at = category.dms.iter().position(|d| d == room).unwrap_or(0);
    let to = at as i64 + i64::from(step);
    if to < 0 || to as usize >= category.dms.len() {
        return false;
    }
    category.dms.swap(at, to as usize);
    true
}

pub fn move_category(categories: &mut [Category], id: &str, step: i32) -> bool {
    let Some(at) = categories.iter().position(|c| c.id == id) else { return false };
    let to = at as i64 + i64::from(step);
    if to < 0 || to as usize >= categories.len() {
        return false;
    }
    categories.swap(at, to as usize);
    true
}

/// A category's DMs in the order they are listed: by the last message, newest first (a DM nothing is known of
/// keeps its place after those that are known), or by hand.
pub fn listed(category: &Category, last: &HashMap<String, u64>, by_last: bool) -> Vec<String> {
    let mut dms = category.dms.clone();
    if by_last {
        dms.sort_by_key(|room| std::cmp::Reverse(last.get(room).copied().unwrap_or(0)));
    }
    dms
}

fn plain_count(n: usize, word: &str) -> String {
    if n == 1 { format!("1 {word}") } else { format!("{n} {word}s") }
}

/// Every mark the pinned DMs, the group category and a folded-away rest ask for. `dms` is what the sidebar lists;
/// a pinned DM it doesn't list (a closed one) is left alone.
pub fn plan(categories: &[Category], dms: &[Dm], last: &HashMap<String, u64>, auto_folded: bool, opts: &Opts) -> Vec<RowMark> {
    let by_id: HashMap<&str, &Dm> = dms.iter().map(|dm| (dm.id.as_str(), dm)).collect();
    let mut all: Vec<Category> = categories.to_vec();
    let pinned: HashSet<&str> = categories.iter().flat_map(|c| c.dms.iter().map(String::as_str)).collect();
    if let Some(name) = &opts.groups {
        let rooms: Vec<String> = dms.iter().filter(|dm| dm.group && !pinned.contains(dm.id.as_str())).map(|dm| dm.id.clone()).collect();
        if !rooms.is_empty() {
            all.push(Category { id: AUTO_GROUPS.to_owned(), name: name.clone(), colour: String::new(), collapsed: auto_folded, dms: rooms });
        }
    }
    let mut marks = Vec::new();
    let mut in_a_category: HashSet<String> = HashSet::new();
    for (index, category) in all.iter().enumerate() {
        let automatic = category.id == AUTO_GROUPS;
        let shown: Vec<String> = listed(category, last, opts.last_message && !automatic).into_iter().filter(|room| by_id.contains_key(room.as_str())).collect();
        let colour = if category.colour.is_empty() { DEFAULT_COLOUR } else { &category.colour };
        let mentions: u64 = shown.iter().filter_map(|room| by_id.get(room.as_str())).map(|dm| dm.mentions).sum();
        for (place, room) in shown.iter().enumerate() {
            in_a_category.insert(room.clone());
            let first = place == 0;
            let mut mark = RowMark::room(room).order(index as i32 * BAND + place as i32).hidden(category.collapsed && !first);
            if opts.headings {
                mark = mark.section(&category.name).section_colour(colour);
            }
            if opts.show_category || (first && !opts.headings) {
                mark = mark.badge(MemberBadge::new(&category.name, "normal").colour(colour).look(opts.look));
            }
            if first {
                if category.collapsed {
                    mark = mark.badge(MemberBadge::new(&format!("+{}", shown.len() - 1), "muted").look(BadgeLook::Plain).icon("pin"));
                } else if opts.amount {
                    mark = mark.badge(MemberBadge::new(&shown.len().to_string(), "muted").look(BadgeLook::Plain).icon("pin"));
                }
                if opts.unread && mentions > 0 {
                    mark = mark.badge(MemberBadge::new(&mentions.to_string(), "danger").icon("at"));
                }
                if opts.fold_button {
                    let (icon, label) = if category.collapsed { ("chevron-right", "Open the category") } else { ("chevron-left", "Fold the category") };
                    mark = mark.button("fold", icon, label);
                }
            }
            if opts.unpin_button && !automatic {
                mark = mark.button("unpin", "pin-off", "Unpin DM");
            }
            let own = if automatic { "Not pinned".to_owned() } else { format!("{} of {}", place + 1, shown.len()) };
            mark = mark.tooltip(&format!("{} \u{b7} {}\n{}", category.name, plain_count(shown.len(), "DM"), own));
            marks.push(mark);
        }
    }
    if opts.fold_rest {
        for dm in dms {
            if !in_a_category.contains(&dm.id) {
                marks.push(RowMark::room(&dm.id).hidden(true));
            }
        }
    }
    marks
}

enum Dialog {
    None,
    /// The Pin DM window about a room.
    Pin(String),
    /// The category form: the room to pin into it when it is new, or the category being edited.
    Form { room: Option<String>, edit: Option<String>, name: String, colour: String },
    /// Unpin everything, asked first.
    UnpinAll,
}

struct Pins {
    host: Host,
    dms: Vec<Dm>,
    last: HashMap<String, u64>,
    queue: Vec<String>,
    marked: Vec<String>,
    dialog: Dialog,
    started: bool,
    page_open: bool,
}

impl Default for Pins {
    fn default() -> Self {
        Pins { host: Host::default(), dms: Vec::new(), last: HashMap::new(), queue: Vec::new(), marked: Vec::new(), dialog: Dialog::None, started: false, page_open: false }
    }
}

impl Pins {
    fn categories(&self) -> Vec<Category> {
        self.host.get("categories").unwrap_or_default()
    }

    fn save(&mut self, categories: &[Category]) {
        self.host.put("categories", &categories.to_vec());
    }

    fn auto_folded(&self) -> bool {
        self.host.get("auto_folded").unwrap_or(false)
    }

    fn opts(&self) -> Opts {
        let name = self.host.string("group_category_name");
        Opts {
            last_message: self.host.string("pin_order") != "custom",
            show_category: self.host.boolean("show_category"),
            amount: self.host.boolean("channel_amount"),
            unread: self.host.boolean("unread_amount"),
            unpin_button: self.host.boolean("unpin_button"),
            fold_button: self.host.boolean("fold_button"),
            look: BadgeLook::parse(&self.host.string("badge_look")).unwrap_or(BadgeLook::Tint),
            fold_rest: self.host.boolean("can_collapse_dm_section") && self.host.boolean("dm_section_collapsed"),
            groups: self.host.boolean("group_category").then(|| if name.trim().is_empty() { "Groups".to_owned() } else { name }),
            headings: self.host.boolean("headings"),
        }
    }

    fn name_of(&self, room: &str) -> String {
        self.dms.iter().find(|dm| dm.id == room).map(|dm| dm.name.clone()).filter(|name| !name.is_empty()).unwrap_or_else(|| "This DM".to_owned())
    }

    fn list_dms(&mut self) {
        if let HostReturn::Ok(Value::Array(list)) = kit::request::Request::new(method::ROOMS_LIST, json!({})).call() {
            self.dms = list
                .iter()
                .filter(|room| room["dm"].as_bool().unwrap_or(false))
                .filter_map(|room| {
                    Some(Dm { id: room["id"].as_str()?.to_owned(), name: room["name"].as_str().unwrap_or_default().to_owned(), group: room["group"].as_bool().unwrap_or(false), mentions: room["mentions"].as_u64().unwrap_or(0) })
                })
                .collect();
        }
    }

    /// Marks every DM the plan names, and takes the marks back from the ones it no longer does.
    fn apply(&mut self) {
        self.list_dms();
        let marks = plan(&self.categories(), &self.dms, &self.last, self.auto_folded(), &self.opts());
        let mut now: Vec<String> = Vec::new();
        for mark in &marks {
            if mark.send() {
                if let Some(room) = mark.request().payload["room"].as_str() {
                    now.push(room.to_owned());
                }
            }
        }
        for room in std::mem::take(&mut self.marked) {
            if !now.contains(&room) {
                rows::clear(Some(&room)).done();
            }
        }
        self.marked = now;
    }

    fn next_batch(&mut self) {
        let take = BATCH.min(self.queue.len());
        for room in self.queue.drain(..take).collect::<Vec<_>>() {
            if let Some(answer) = self.host.ask(method::MESSAGES_HISTORY, json!({ "room": room, "limit": 1 }), &format!("h:{room}")) {
                self.keep(&room, &answer);
            }
        }
        if !self.queue.is_empty() {
            let _ = yapfast_pdk::timers::after(GAP_MS, "batch");
        }
    }

    fn keep(&mut self, room: &str, answer: &HostReturn) {
        if let HostReturn::Ok(Value::Array(list)) = answer
            && let Some(at) = list.last().and_then(|message| message["at"].as_u64())
        {
            let known = self.last.entry(room.to_owned()).or_insert(0);
            *known = (*known).max(at);
        }
    }

    fn redraw(&self) {
        if self.page_open {
            self.page();
        }
        if let Dialog::Pin(room) = &self.dialog {
            self.pin_dialog(room);
        }
    }

    fn close(&mut self) {
        self.dialog = Dialog::None;
        ui::clear_slot("dialog");
    }

    // ---- The windows ----

    fn pin_dialog(&self, room: &str) {
        let categories = self.categories();
        let name = self.name_of(room);
        let mut rows = vec![ui::row([ui::title("Pin DM")]), ui::row([ui::muted(&name)])];
        let current = category_of(&categories, room);
        let custom = self.host.string("pin_order") == "custom";
        match current {
            Some(at) => {
                let category = &categories[at];
                rows.push(ui::row([ui::icon_text("pin", &format!("Pinned in {}", category.name))]));
                if custom {
                    let place = category.dms.iter().position(|d| d == room).unwrap_or(0);
                    rows.push(ui::row([
                        ui::enabled(ui::secondary("up", "Move up"), place > 0),
                        ui::enabled(ui::secondary("down", "Move down"), place + 1 < category.dms.len()),
                    ]));
                }
                let others: Vec<&Category> = categories.iter().filter(|c| c.id != category.id).collect();
                if !others.is_empty() {
                    rows.push(ui::row([ui::caption("Move to")]));
                    for other in others {
                        rows.push(ui::row([ui::list_row("", &other.name, &plain_count(other.dms.len(), "DM"), false, [ui::small(ui::secondary(&format!("pin.{}", other.id), "Move here"))])]));
                    }
                }
                rows.push(ui::row([ui::danger("unpin", "Unpin DM")]));
            }
            None => {
                rows.push(ui::row([ui::caption("Pin to")]));
                for category in &categories {
                    rows.push(ui::row([ui::list_row("", &category.name, &plain_count(category.dms.len(), "DM"), false, [ui::small(ui::secondary(&format!("pin.{}", category.id), "Pin here"))])]));
                }
                rows.push(ui::row([ui::primary("new", "Add category")]));
            }
        }
        if self.host.boolean("can_collapse_dm_section") {
            let folded = self.host.boolean("dm_section_collapsed");
            rows.push(ui::row([ui::secondary("rest", if folded { "Show the other DMs" } else { "Fold the other DMs away" })]));
        }
        rows.push(ui::end_buttons([ui::ghost("close", "Done")]));
        ui::dialog(ui::tree(rows));
    }

    fn form_dialog(&self) {
        let Dialog::Form { room, edit, name, colour } = &self.dialog else { return };
        let title = if edit.is_some() { "Edit Category" } else { "New Category" };
        let mut rows = vec![ui::row([ui::title(title)])];
        if let Some(room) = room {
            rows.push(ui::row([ui::muted(&format!("Pins {}", self.name_of(room)))]));
        }
        rows.extend(ui::group("Name", [ui::row([ui::input("name", "Category name", name)])]));
        rows.extend(ui::group("Colour", [ui::row([ui::color("colour", colour)])]));
        let label = if edit.is_some() { "Save" } else { "Create" };
        rows.push(ui::dialog_buttons(Some(("cancel", "Cancel")), ("save", label), "primary"));
        ui::dialog(ui::tree(rows));
    }

    fn open_form(&mut self, room: Option<String>, edit: Option<String>) {
        let categories = self.categories();
        let (name, colour) = match edit.as_deref().and_then(|id| categories.iter().find(|c| c.id == id)) {
            Some(category) => (category.name.clone(), if category.colour.is_empty() { DEFAULT_COLOUR.to_owned() } else { category.colour.clone() }),
            None => (format!("Pin Category {}", categories.len() + 1), DEFAULT_COLOUR.to_owned()),
        };
        self.dialog = Dialog::Form { room, edit, name, colour };
        self.form_dialog();
    }

    /// The plugin's page: its settings, then each category with its DMs and what can be done to them.
    fn page(&self) {
        let categories = self.categories();
        let custom = self.host.string("pin_order") == "custom";
        let mut rows = vec![ui::row([ui::muted("Right-click a DM and choose Pin DM, or start a category here. Each category is a heading on the DM home, with its DMs under it.")])];
        rows.extend(form::sections(SECTIONS));
        let caption = if categories.is_empty() { "Categories".to_owned() } else { format!("Categories \u{b7} {}", categories.len()) };
        rows.push(ui::row([ui::caption(&caption)]));
        if categories.is_empty() {
            rows.push(ui::row([ui::empty_state("pin", "Nothing pinned yet", "Right-click a DM and choose Pin DM, or start a category below.")]));
        }
        for (at, category) in categories.iter().enumerate() {
            let sub = format!("{} \u{b7} {}", if category.colour.is_empty() { DEFAULT_COLOUR } else { &category.colour }, plain_count(category.dms.len(), "DM"));
            let id = &category.id;
            rows.push(ui::row([ui::list_row("", &category.name, &sub, false, [
                ui::small(ui::ghost(&format!("edit.{id}"), "Edit")),
                ui::small(ui::enabled(ui::ghost(&format!("cup.{id}"), "Up"), at > 0)),
                ui::small(ui::enabled(ui::ghost(&format!("cdown.{id}"), "Down"), at + 1 < categories.len())),
                ui::small(ui::ghost(&format!("fold.{id}"), if category.collapsed { "Open" } else { "Fold" })),
                ui::small(ui::danger(&format!("delete.{id}"), "Delete")),
            ])]));
            for (place, room) in listed(category, &self.last, !custom).iter().enumerate() {
                let mut actions = Vec::new();
                if custom {
                    let stored = category.dms.iter().position(|d| d == room).unwrap_or(0);
                    actions.push(ui::small(ui::enabled(ui::ghost(&format!("dup.{}", short(room)), "Up"), stored > 0)));
                    actions.push(ui::small(ui::enabled(ui::ghost(&format!("ddown.{}", short(room)), "Down"), stored + 1 < category.dms.len())));
                }
                actions.push(ui::small(ui::ghost(&format!("unpin.{}", short(room)), "Unpin")));
                rows.push(ui::row([ui::list_row("", &self.name_of(room), &format!("{} of {}", place + 1, category.dms.len()), true, actions)]));
            }
        }
        rows.push(ui::row([ui::primary("newcat", "New category")]));
        if !categories.is_empty() {
            rows.push(ui::row([ui::setting("Unpin all", "Every pinned DM goes back to the DM list; the categories go too.", ui::small(ui::danger("unpin_all", "Unpin all")))]));
        }
        ui::set_slot("settings.page", ui::tree(rows));
    }

    // ---- What a press does ----

    fn pinned(&mut self, room: &str, category: &str) {
        let mut categories = self.categories();
        let top = self.host.string("new_pin_position") == "top";
        if pin(&mut categories, room, category, top) {
            let name = categories.iter().find(|c| c.id == category).map(|c| c.name.clone()).unwrap_or_default();
            self.save(&categories);
            ui::toast(&format!("Pinned {} in {name}", self.name_of(room)));
        }
        self.apply();
    }

    fn unpinned(&mut self, room: &str) -> bool {
        let mut categories = self.categories();
        let had = unpin(&mut categories, room);
        if had {
            self.save(&categories);
            self.apply();
        }
        had
    }

    fn fold(&mut self, id: &str) {
        let mut categories = self.categories();
        if id == AUTO_GROUPS {
            let now = !self.auto_folded();
            self.host.put("auto_folded", &now);
        } else if let Some(category) = categories.iter_mut().find(|c| c.id == id) {
            category.collapsed = !category.collapsed;
            self.save(&categories);
        }
        self.apply();
    }

    /// The category a room's row belongs to now, for the fold button on its first row.
    fn category_id_of(&self, room: &str) -> Option<String> {
        let categories = self.categories();
        if let Some(at) = category_of(&categories, room) {
            return Some(categories[at].id.clone());
        }
        let opts = self.opts();
        let pinned: HashSet<&str> = categories.iter().flat_map(|c| c.dms.iter().map(String::as_str)).collect();
        (opts.groups.is_some() && self.dms.iter().any(|dm| dm.id == room && dm.group && !pinned.contains(room))).then(|| AUTO_GROUPS.to_owned())
    }

    fn pin_widget(&mut self, room: &str, id: &str) {
        match id {
            "close" => self.close(),
            "new" => self.open_form(Some(room.to_owned()), None),
            "unpin" => {
                if self.unpinned(room) {
                    ui::toast(&format!("Unpinned {}", self.name_of(room)));
                }
                self.close();
            }
            "up" | "down" => {
                let mut categories = self.categories();
                if move_dm(&mut categories, room, if id == "up" { -1 } else { 1 }) {
                    self.save(&categories);
                    self.apply();
                }
                self.redraw();
            }
            "rest" => {
                let now = !self.host.boolean("dm_section_collapsed");
                self.host.set("dm_section_collapsed", now);
                self.apply();
                self.redraw();
            }
            other => {
                if let Some(category) = other.strip_prefix("pin.") {
                    self.pinned(room, category);
                    self.redraw();
                }
            }
        }
    }

    fn form_widget(&mut self, id: &str, value: &str) {
        let Dialog::Form { room, edit, name, colour } = &mut self.dialog else { return };
        match id {
            "name" => *name = value.to_owned(),
            // Each keystroke comes: only a whole colour is kept.
            "colour" => {
                if let Some(whole) = ui::hex_colour(value) {
                    *colour = whole;
                }
            }
            "cancel" => self.close(),
            "save" => {
                let (room, edit, name, colour) = (room.clone(), edit.clone(), name.trim().to_owned(), colour.clone());
                if name.is_empty() {
                    ui::toast("A category needs a name");
                    return;
                }
                let mut categories = self.categories();
                let target = match edit {
                    Some(id) => {
                        if let Some(category) = categories.iter_mut().find(|c| c.id == id) {
                            category.name = name;
                            category.colour = colour;
                        }
                        id
                    }
                    None => {
                        let id = next_id(&categories);
                        categories.push(Category { id: id.clone(), name, colour, collapsed: false, dms: Vec::new() });
                        id
                    }
                };
                self.save(&categories);
                let pinned_room = room;
                self.close();
                if let Some(room) = pinned_room {
                    self.pinned(&room, &target);
                } else {
                    self.apply();
                }
                self.redraw();
            }
            _ => {}
        }
    }

    fn page_widget(&mut self, id: &str) {
        match id {
            "#opened" => {
                self.page_open = true;
                self.list_dms();
            }
            "newcat" => return self.open_form(None, None),
            "unpin_all" => {
                self.dialog = Dialog::UnpinAll;
                ui::dialog(ui::tree([
                    ui::row([ui::title("Unpin all")]),
                    ui::row([ui::text("Are you sure you want to unpin all pinned DMs?")]),
                    ui::dialog_buttons(Some(("cancel", "Cancel")), ("unpin_all_yes", "Unpin all"), "danger"),
                ]));
                return;
            }
            _ => {
                let mut categories = self.categories();
                let changed = if let Some(category) = id.strip_prefix("edit.") {
                    return self.open_form(None, Some(category.to_owned()));
                } else if let Some(category) = id.strip_prefix("cup.") {
                    move_category(&mut categories, category, -1)
                } else if let Some(category) = id.strip_prefix("cdown.") {
                    move_category(&mut categories, category, 1)
                } else if let Some(category) = id.strip_prefix("fold.") {
                    return self.fold_and_page(category);
                } else if let Some(category) = id.strip_prefix("delete.") {
                    let before = categories.len();
                    categories.retain(|c| c.id != category);
                    categories.len() != before
                } else if let Some(room) = id.strip_prefix("dup.") {
                    move_dm(&mut categories, &room_of(room), -1)
                } else if let Some(room) = id.strip_prefix("ddown.") {
                    move_dm(&mut categories, &room_of(room), 1)
                } else if let Some(room) = id.strip_prefix("unpin.") {
                    unpin(&mut categories, &room_of(room))
                } else {
                    false
                };
                if changed {
                    self.save(&categories);
                    self.apply();
                }
            }
        }
        self.page();
    }

    fn fold_and_page(&mut self, id: &str) {
        self.fold(id);
        self.page();
    }
}

impl Plugin for Pins {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        if !self.started {
            self.started = true;
            self.list_dms();
            if self.host.boolean("fetch_recent") {
                let listed: Vec<String> = self.dms.iter().map(|dm| dm.id.clone()).collect();
                let pinned: Vec<String> = self.categories().iter().flat_map(|c| c.dms.clone()).filter(|room| listed.contains(room)).collect();
                self.queue = pinned.into_iter().take(FIRST).collect();
                self.next_batch();
            }
        }
        self.apply();
        self.page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let mut changed = answers.touched();
        for (tag, answer) in &answers.replies {
            if let Some(room) = tag.strip_prefix("h:") {
                self.keep(room, answer);
                changed = true;
            }
        }
        if changed {
            self.apply();
            self.page();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        let Some(room) = event.room().filter(|room| is_dm(room)).map(str::to_owned) else { return Ok(()) };
        if let Some(message) = event.message() {
            let view = yapfast_pdk::json::to_value(&message).unwrap_or(Value::Null);
            if let Some(at) = view["at"].as_u64() {
                let known = self.last.entry(room).or_insert(0);
                *known = (*known).max(at);
            }
        }
        // A new message moves the DM in its category; a new DM may be one of the group chats.
        self.apply();
        Ok(())
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag == "batch" {
            self.next_batch();
            self.apply();
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        if let Some(press) = RowPress::of(&input) {
            match press.button.as_str() {
                "unpin" => {
                    if self.unpinned(&press.room) {
                        ui::toast(&format!("Unpinned {}", self.name_of(&press.room)));
                    }
                }
                "fold" => {
                    if let Some(id) = self.category_id_of(&press.room) {
                        self.fold(&id);
                    }
                }
                _ => {}
            }
            self.redraw();
            return;
        }
        match input {
            Input::Menu { action, target } if action == "pin" => {
                self.list_dms();
                self.dialog = Dialog::Pin(target.clone());
                self.pin_dialog(&target);
            }
            Input::Widget { slot, id, .. } if slot == "settings.page" => self.page_widget(&id),
            Input::Widget { slot, id, value, .. } if slot == "dialog" => match &self.dialog {
                Dialog::Pin(room) => {
                    let room = room.clone();
                    self.pin_widget(&room, &id);
                }
                Dialog::Form { .. } => self.form_widget(&id, &value),
                Dialog::UnpinAll => {
                    if id == "unpin_all_yes" {
                        self.save(&[]);
                        self.apply();
                        ui::toast("Unpinned every DM");
                    }
                    self.close();
                    self.redraw();
                }
                Dialog::None => {}
            },
            Input::Dismissed { slot } if slot == "dialog" => self.dialog = Dialog::None,
            _ => {}
        }
    }
}

yapfast_plugin!(Pins);

#[cfg(test)]
mod tests {
    use super::*;

    fn cat(id: &str, name: &str, dms: &[&str]) -> Category {
        Category { id: id.into(), name: name.into(), colour: "#ff0000".into(), collapsed: false, dms: dms.iter().map(|d| (*d).into()).collect() }
    }

    fn dm(id: &str, name: &str, group: bool, mentions: u64) -> Dm {
        Dm { id: id.into(), name: name.into(), group, mentions }
    }

    #[test]
    fn manifest_parses() {
        let manifest: Value = yapfast_pdk::json::from_str(super::MANIFEST).expect("the manifest is JSON");
        assert!(manifest["settings"].is_array());
    }

    #[test]
    fn pinning_moves_a_dm_between_categories() {
        let mut cats = vec![cat("c1", "Friends", &["a"]), cat("c2", "Work", &[])];
        assert!(pin(&mut cats, "b", "c1", false));
        assert!(pin(&mut cats, "z", "c1", true));
        assert_eq!(cats[0].dms, ["z", "a", "b"]);
        assert!(pin(&mut cats, "a", "c2", false));
        assert_eq!(cats[0].dms, ["z", "b"]);
        assert_eq!(cats[1].dms, ["a"]);
        assert!(!pin(&mut cats, "a", "nope", false), "an unknown category pins nothing");
        assert!(unpin(&mut cats, "a") && !unpin(&mut cats, "a"));
    }

    #[test]
    fn moving_stops_at_the_ends() {
        let mut cats = vec![cat("c1", "A", &["x", "y"]), cat("c2", "B", &[])];
        assert!(!move_dm(&mut cats, "x", -1));
        assert!(move_dm(&mut cats, "x", 1));
        assert_eq!(cats[0].dms, ["y", "x"]);
        assert!(!move_dm(&mut cats, "x", 1));
        assert!(move_category(&mut cats, "c1", 1) && cats[0].id == "c2");
        assert!(!move_category(&mut cats, "c1", 1));
        assert_eq!(next_id(&cats), "c3");
    }

    #[test]
    fn the_last_message_sorts_a_category_and_unknown_ones_follow() {
        let category = cat("c1", "A", &["x", "y", "z"]);
        let last: HashMap<String, u64> = [("y".to_owned(), 9), ("z".to_owned(), 5)].into();
        assert_eq!(listed(&category, &last, true), ["y", "z", "x"]);
        assert_eq!(listed(&category, &last, false), ["x", "y", "z"]);
    }

    fn orders(marks: &[RowMark]) -> Vec<(String, i64)> {
        marks.iter().map(|m| { let p = m.request().payload; (p["room"].as_str().unwrap().to_owned(), p["order"].as_i64().unwrap_or(-1)) }).collect()
    }

    #[test]
    fn categories_keep_their_dms_together_in_order() {
        let cats = vec![cat("c1", "Friends", &["a", "b"]), cat("c2", "Work", &["c"])];
        let dms = [dm("a", "Ann", false, 0), dm("b", "Bob", false, 2), dm("c", "Cy", false, 0), dm("d", "Di", false, 0)];
        let last: HashMap<String, u64> = [("b".to_owned(), 7)].into();
        let marks = plan(&cats, &dms, &last, false, &Opts::default());
        assert_eq!(orders(&marks), [("b".into(), 0), ("a".into(), 1), ("c".into(), 1000)], "the unpinned d is not marked");
        let first = marks[0].request().payload;
        assert_eq!(first["section"], "Friends");
        assert_eq!(first["section_colour"], "#ff0000", "the heading in the category's colour");
        assert_eq!(marks[2].request().payload["section"], "Work");
        assert_eq!(first["badges"][0]["text"], "Friends");
        assert_eq!(first["badges"][0]["colour"], "#ff0000");
        assert_eq!(first["badges"][1]["text"], "2", "the count");
        assert_eq!(first["badges"][2]["text"], "2", "the unread mentions");
        assert_eq!(first["buttons"][0]["id"], "fold");
        assert_eq!(first["buttons"][1]["id"], "unpin");
        let second = marks[1].request().payload;
        assert_eq!(second["badges"].as_array().unwrap().len(), 1);
        assert_eq!(second["tooltip"], "Friends \u{b7} 2 DMs\n2 of 2");
        // Without headings (an older host) the first DM of a category carries its name whatever the switch says.
        let plain = plan(&cats, &dms, &last, false, &Opts { headings: false, show_category: false, ..Opts::default() });
        let first = plain[0].request().payload;
        assert!(first.get("section").is_none() && first.get("section_colour").is_none());
        assert_eq!(first["badges"][0]["text"], "Friends");
        assert!(plain[1].request().payload.get("badges").is_none());
    }

    #[test]
    fn a_folded_category_shows_its_first_dm_and_how_many_hide() {
        let mut folded = cat("c1", "Friends", &["a", "b", "c"]);
        folded.collapsed = true;
        let dms = [dm("a", "A", false, 0), dm("b", "B", false, 0), dm("c", "C", false, 0)];
        let marks = plan(&[folded], &dms, &HashMap::new(), false, &Opts { last_message: false, ..Opts::default() });
        let payloads: Vec<Value> = marks.iter().map(|m| m.request().payload).collect();
        assert!(payloads[0].get("hidden").is_none());
        assert_eq!(payloads[0]["badges"][1]["text"], "+2");
        assert_eq!(payloads[0]["buttons"][0]["label"], "Open the category");
        assert_eq!(payloads[1]["hidden"], true);
        assert_eq!(payloads[2]["hidden"], true);
    }

    #[test]
    fn the_rest_can_fold_away_and_groups_get_a_category() {
        let cats = vec![cat("c1", "Friends", &["a"])];
        let dms = [dm("a", "A", false, 0), dm("g", "Crew", true, 0), dm("p", "Pal", false, 0)];
        let opts = Opts { fold_rest: true, groups: Some("Groups".into()), ..Opts::default() };
        let marks = plan(&cats, &dms, &HashMap::new(), false, &opts);
        let by_room: HashMap<String, Value> = marks.iter().map(|m| { let p = m.request().payload; (p["room"].as_str().unwrap().to_owned(), p) }).collect();
        assert_eq!(by_room["g"]["order"], 1000);
        assert_eq!(by_room["g"]["badges"][0]["text"], "Groups");
        assert!(by_room["g"]["buttons"].as_array().unwrap().iter().all(|b| b["id"] != "unpin"), "the automatic category can't be unpinned from");
        assert_eq!(by_room["p"]["hidden"], true);
        assert!(by_room["a"].get("hidden").is_none());
    }

    #[test]
    fn a_pinned_dm_the_sidebar_does_not_list_is_left_alone() {
        let cats = vec![cat("c1", "Friends", &["gone", "a"])];
        let marks = plan(&cats, &[dm("a", "A", false, 0)], &HashMap::new(), false, &Opts::default());
        assert_eq!(orders(&marks), [("a".into(), 0)]);
    }
}
