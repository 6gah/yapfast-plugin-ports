//! Channel Tabs: the channels you visit in tabs over the conversation, like a
//! browser, with a bookmark bar under them.
//!
//! A port of Equicord's ChannelTabs (GPL-3.0-or-later; TheSun, TheKodeToad,
//! keifufu, Nickyux, DiabeloDEV, justjxke, keircn) and BetterDiscord's
//! ChannelTabs (samfundev, l0c4lh057, CarJem Generations), built from their
//! source. Yapfast draws the strip itself (`ui.set_tabs`): this plugin keeps
//! the tabs, their order and history, the closed ones, the bookmarks, and
//! does what the original does on each click, key and channel switch
//! (`util/tabs.tsx`: createTab, closeTab, handleChannelSwitch, moveToTab,
//! openStartupTabs, reopenClosedTab, navigateToBookmark).

use std::collections::HashMap;

use kit::Host;
use kit::ui;
use serde::{Deserialize, Serialize};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::ui::{Tab as HostTab, TabStrip};
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// Where the tabs of the last session live (`ChannelTabs_openChannels_v2`).
const OPEN_TABS: &str = "open_tabs";
const OPEN_INDEX: &str = "open_index";
/// The start set (`tabSet`).
const TAB_SET: &str = "tab_set";
/// The bookmarks (`bookmarks`).
const BOOKMARKS: &str = "bookmarks";
/// The most closed tabs remembered for Reopen closed tab.
const CLOSED_KEPT: usize = 32;
/// A tab's id in the strip, and a bookmark's.
const TAB: &str = "t";
const BOOKMARK: &str = "b";

/// One open tab: its number, its room, and whether it shows its icon alone.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabState {
    pub id: u32,
    pub room: String,
    #[serde(default)]
    pub compact: bool,
}

/// One bookmark: a room with a name of its own, or a folder of them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bookmark {
    #[serde(default)]
    pub room: String,
    #[serde(default)]
    pub name: String,
    /// A folder's colour, `#rrggbb`, and its bookmarks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<Bookmark>,
}

impl Bookmark {
    pub fn is_folder(&self) -> bool {
        self.room.is_empty()
    }
}

/// What the sidebar says of a room, kept for the tabs' labels and faces.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RoomInfo {
    pub name: String,
    pub dm: bool,
    pub server: Option<String>,
}

#[derive(Default)]
struct ChannelTabs {
    host: Host,
    tabs: Vec<TabState>,
    /// The open tab, and the order tabs were opened in, most recent last.
    open: Option<u32>,
    history: Vec<u32>,
    closed: Vec<TabState>,
    bookmarks: Vec<Bookmark>,
    rooms: HashMap<String, RoomInfo>,
    next_id: u32,
    /// The conversation that is open.
    current: String,
    /// The room this plugin asked to open (a tab's click, a close), whose
    /// `room_selected` changes no tab.
    navigating: Option<String>,
    /// A bookmark opened apart from the tabs: the next `room_selected` is
    /// its, and leaves the tabs alone.
    viewing_bookmark: bool,
    /// When the person last moved between channels (rapid navigation).
    last_switch_ms: u64,
    restored: bool,
    /// The bookmark folder whose list is open as a dialog.
    folder_open: Option<usize>,
    /// The bookmark being edited in a dialog, and the words typed so far.
    editing: Option<(usize, Option<usize>)>,
    edit_name: String,
}

fn now_ms() -> u64 {
    io::now_ms()
}

/// What reaches the host, as no-ops off wasm so the unit tests run the
/// plugin's logic without a helper.
#[cfg(target_arch = "wasm32")]
mod io {
    use super::*;

    pub fn now_ms() -> u64 {
        kit::now_ms()
    }

    pub fn set_tabs(strip: &TabStrip) {
        let _ = yapfast_pdk::ui::set_tabs(strip);
    }

    pub fn clear_tabs() {
        let _ = yapfast_pdk::ui::clear_tabs();
    }

    pub fn toast(text: &str) {
        kit::ui::toast(text);
    }

    pub fn dialog(tree: Value) {
        ui::dialog(tree);
    }

    pub fn close_dialog() {
        io::close_dialog();
    }

    pub fn open_room(room: &str) {
        let _ = yapfast_pdk::call::send(method::DISCORD_OPEN_ROOM, json!({ "room": room }));
    }

    pub fn mark_read(room: &str) {
        let _ = yapfast_pdk::call::send(method::DISCORD_MARK_READ, json!({ "room": room }));
    }

    pub fn put<T: serde::Serialize>(host: &mut Host, key: &str, value: &T) {
        host.put(key, value);
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod io {
    use super::*;

    pub fn now_ms() -> u64 {
        0
    }
    pub fn set_tabs(_: &TabStrip) {}
    pub fn clear_tabs() {}
    pub fn toast(_: &str) {}
    pub fn dialog(_: Value) {}
    pub fn close_dialog() {}
    pub fn open_room(_: &str) {}
    pub fn mark_read(_: &str) {}
    pub fn put<T: serde::Serialize>(_: &mut Host, _: &str, _: &T) {}
}

/// The room a menu target names: a channel's, a thread's or a group DM's own id.
fn room_of_target(target: &str) -> Option<String> {
    (target.starts_with("discord:") && target.matches(':').count() >= 2).then(|| target.to_owned())
}

/// Which tab a strip id names.
fn tab_id(strip_id: &str) -> Option<u32> {
    strip_id.strip_prefix(TAB)?.parse().ok()
}

/// Which bookmark a strip id names: its index, and its place in a folder.
fn bookmark_at(strip_id: &str) -> Option<(usize, Option<usize>)> {
    let rest = strip_id.strip_prefix(BOOKMARK)?;
    let mut parts = rest.split('.');
    let index: usize = parts.next()?.parse().ok()?;
    let inner = parts.next().and_then(|part| part.parse().ok());
    Some((index, inner))
}

impl ChannelTabs {
    // ------------------------------------------------------------ settings

    fn setting_on(&self, key: &str) -> bool {
        self.host.boolean(key)
    }

    fn startup(&self) -> String {
        self.host.string("on_startup")
    }

    fn max_tabs(&self) -> usize {
        self.host.integer("max_open_tabs").max(0) as usize
    }

    // --------------------------------------------------------------- rooms

    fn info(&self, room: &str) -> RoomInfo {
        self.rooms.get(room).cloned().unwrap_or_default()
    }

    fn label(&self, room: &str) -> String {
        let info = self.info(room);
        if info.name.is_empty() {
            "Unknown channel".to_owned()
        } else {
            info.name
        }
    }

    fn server_of(&self, room: &str) -> Option<String> {
        self.rooms.get(room).and_then(|info| info.server.clone())
    }

    fn read_rooms(&mut self, answer: &HostReturn) {
        let HostReturn::Ok(Value::Array(rooms)) = answer else {
            return;
        };
        for room in rooms {
            let Some(id) = room["id"].as_str() else {
                continue;
            };
            self.rooms.insert(
                id.to_owned(),
                RoomInfo {
                    name: room["name"].as_str().unwrap_or_default().to_owned(),
                    dm: room["dm"].as_bool().unwrap_or(false),
                    server: room["server"].as_str().map(str::to_owned),
                },
            );
        }
    }

    fn read_room_view(&mut self, room: &Value) {
        if let Some(id) = room["id"].as_str() {
            self.rooms.insert(
                id.to_owned(),
                RoomInfo {
                    name: room["name"].as_str().unwrap_or_default().to_owned(),
                    dm: room["dm"].as_bool().unwrap_or(false),
                    server: room["server"].as_str().map(str::to_owned),
                },
            );
        }
    }

    fn ask_rooms(&mut self) {
        if let Some(answer) = self.host.ask(method::ROOMS_LIST, json!({ "limit": 400 }), "rooms") {
            self.read_rooms(&answer);
        }
    }

    // ---------------------------------------------------------------- tabs

    fn tab_index(&self, id: u32) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.id == id)
    }

    fn open_tab(&self) -> Option<&TabState> {
        self.open.and_then(|id| self.tabs.iter().find(|tab| tab.id == id))
    }

    fn gen_id(&mut self) -> u32 {
        self.next_id += 1;
        self.next_id
    }

    /// `createTab`: one tab per server reuses the server's tab; past the
    /// most open tabs the current tab takes the room; else a new tab.
    fn create_tab(&mut self, room: &str, switch: bool, compact: Option<bool>, bypass_one: bool) {
        let compact = compact.unwrap_or_else(|| self.setting_on("open_new_tabs_in_compact_mode"));
        let server = self.server_of(room);
        if !bypass_one
            && self.setting_on("one_tab_per_server")
            && let Some(server) = &server
            && let Some(existing) = self
                .tabs
                .iter()
                .position(|tab| self.server_of(&tab.room).as_deref() == Some(server.as_str()))
        {
            self.tabs[existing].room = room.to_owned();
            self.tabs[existing].compact = compact;
            let id = self.tabs[existing].id;
            if switch {
                self.move_to_tab(id);
            }
            self.save();
            return;
        }
        let most = self.max_tabs();
        if most > 0 && self.tabs.len() >= most {
            if let Some(index) = self.open.and_then(|id| self.tab_index(id)) {
                self.tabs[index].room = room.to_owned();
                self.tabs[index].compact = compact;
                let id = self.tabs[index].id;
                if !switch {
                    self.move_to_tab(id);
                }
            }
            self.save();
            return;
        }
        let id = self.gen_id();
        self.tabs.push(TabState {
            id,
            room: room.to_owned(),
            compact,
        });
        if switch {
            self.move_to_tab(id);
        }
        self.save();
    }

    /// `moveToTab`: the tab becomes the open one, its room opens.
    fn move_to_tab(&mut self, id: u32) {
        let Some(tab) = self.tabs.iter().find(|tab| tab.id == id).cloned() else {
            return;
        };
        self.viewing_bookmark = false;
        self.open = Some(id);
        self.history.retain(|held| *held != id);
        self.history.push(id);
        if tab.room != self.current {
            self.navigating = Some(tab.room.clone());
            open_room(&tab.room);
        }
        self.draw();
    }

    /// `closeTab`: never the last tab; the open one closed goes to the most
    /// recently used, else the one to its right, else the first.
    fn close_tab(&mut self, id: u32) {
        if self.tabs.len() <= 1 {
            return;
        }
        let Some(index) = self.tab_index(id) else {
            return;
        };
        let closed = self.tabs.remove(index);
        self.remember_closed(closed);
        self.history.retain(|held| *held != id);
        if self.open == Some(id) {
            let next = self
                .history
                .iter()
                .rev()
                .find(|held| self.tab_index(**held).is_some())
                .copied()
                .unwrap_or_else(|| {
                    let fallback = if index < self.tabs.len() { index } else { 0 };
                    self.tabs[fallback].id
                });
            self.move_to_tab(next);
        }
        self.save();
    }

    fn remember_closed(&mut self, tab: TabState) {
        self.closed.push(tab);
        if self.closed.len() > CLOSED_KEPT {
            self.closed.remove(0);
        }
    }

    fn close_others(&mut self, id: u32) {
        let Some(kept) = self.tabs.iter().find(|tab| tab.id == id).cloned() else {
            return;
        };
        let removed: Vec<TabState> = self.tabs.drain(..).filter(|tab| tab.id != id).collect();
        for tab in removed.into_iter().rev() {
            self.remember_closed(tab);
        }
        self.tabs.push(kept);
        self.history.clear();
        self.move_to_tab(id);
        self.save();
    }

    fn close_right(&mut self, id: u32) {
        let Some(index) = self.tab_index(id) else {
            return;
        };
        let removed: Vec<TabState> = self.tabs.drain(index + 1..).collect();
        for tab in removed.into_iter().rev() {
            self.remember_closed(tab);
        }
        if !self.open.is_some_and(|open| self.tab_index(open).is_some()) {
            let last = self.tabs.last().map(|tab| tab.id);
            if let Some(last) = last {
                self.move_to_tab(last);
            }
        }
        self.save();
    }

    fn close_left(&mut self, id: u32) {
        let Some(index) = self.tab_index(id) else {
            return;
        };
        let removed: Vec<TabState> = self.tabs.drain(..index).collect();
        for tab in removed.into_iter().rev() {
            self.remember_closed(tab);
        }
        if !self.open.is_some_and(|open| self.tab_index(open).is_some()) {
            let first = self.tabs.first().map(|tab| tab.id);
            if let Some(first) = first {
                self.move_to_tab(first);
            }
        }
        self.save();
    }

    fn reopen_closed(&mut self) {
        let Some(tab) = self.closed.pop() else {
            io::toast("No closed tab to reopen");
            return;
        };
        self.create_tab(&tab.room, true, Some(tab.compact), false);
    }

    fn toggle_compact(&mut self, id: u32) {
        if let Some(index) = self.tab_index(id) {
            self.tabs[index].compact = !self.tabs[index].compact;
            self.save();
        }
    }

    fn reorder(&mut self, id: u32, to: usize) {
        let Some(from) = self.tab_index(id) else {
            return;
        };
        let tab = self.tabs.remove(from);
        let to = to.min(self.tabs.len());
        self.tabs.insert(to, tab);
        self.save();
    }

    fn cycle(&mut self, forward: bool) {
        if self.tabs.is_empty() {
            return;
        }
        let at = self
            .open
            .and_then(|id| self.tab_index(id))
            .unwrap_or(0);
        let next = if forward {
            (at + 1) % self.tabs.len()
        } else {
            (at + self.tabs.len() - 1) % self.tabs.len()
        };
        let id = self.tabs[next].id;
        self.move_to_tab(id);
    }

    /// `handleChannelSwitch`: the person opened a channel from the sidebar
    /// (or a link), not from a tab.
    fn channel_switched(&mut self, room: &str) {
        if self.viewing_bookmark && self.setting_on("bookmarks_independent_from_tabs") {
            return;
        }
        self.viewing_bookmark = false;
        let existing = self.tabs.iter().find(|tab| tab.room == room).map(|tab| tab.id);
        if self.setting_on("switch_to_existing_tab")
            && let Some(id) = existing
        {
            self.open = Some(id);
            self.history.retain(|held| *held != id);
            self.history.push(id);
            self.save();
            return;
        }
        if self.setting_on("create_new_tab_if_not_exists") {
            let now = now_ms();
            let window_ms = (self.host.number("rapid_navigation_threshold").max(1.0) * 1000.0) as u64;
            let rapid = now.saturating_sub(self.last_switch_ms) < window_ms;
            self.last_switch_ms = now;
            if rapid
                && self.setting_on("enable_rapid_navigation")
                && let Some(index) = self.open.and_then(|id| self.tab_index(id))
                && self.tabs[index].room != room
            {
                self.tabs[index].room = room.to_owned();
                self.save();
                return;
            }
            if existing.is_none() {
                self.create_tab(room, true, None, false);
            } else if let Some(id) = existing {
                self.open = Some(id);
                self.save();
            }
            return;
        }
        // The default: the current tab follows the person.
        if let Some(index) = self.open.and_then(|id| self.tab_index(id)) {
            if self.tabs[index].room != room {
                self.tabs[index].room = room.to_owned();
                self.save();
            }
        } else {
            self.create_tab(room, true, None, false);
        }
    }

    // ------------------------------------------------------------ start up

    /// `openStartupTabs`, once the open room is known.
    fn restore(&mut self) {
        if self.restored || self.current.is_empty() {
            return;
        }
        self.restored = true;
        self.closed.clear();
        self.history.clear();
        match self.startup().as_str() {
            "remember" => {
                let saved: Vec<TabState> = self.host.get(OPEN_TABS).unwrap_or_default();
                let index: usize = self.host.get(OPEN_INDEX).unwrap_or(0);
                if saved.is_empty() {
                    io::toast("Channel Tabs: no saved tabs to restore");
                } else {
                    for tab in &saved {
                        self.create_tab(&tab.room, false, Some(tab.compact), true);
                    }
                    self.open = self.tabs.get(index).or(self.tabs.first()).map(|tab| tab.id);
                }
            }
            "preset" => {
                let set: Vec<TabState> = self.host.get(TAB_SET).unwrap_or_default();
                for tab in &set {
                    self.create_tab(&tab.room, false, Some(tab.compact), true);
                }
                self.open = self.tabs.first().map(|tab| tab.id);
            }
            _ => {}
        }
        if self.tabs.is_empty() {
            let current = self.current.clone();
            self.create_tab(&current, false, None, true);
            self.open = self.tabs.first().map(|tab| tab.id);
        }
        if let Some(id) = self.open {
            self.move_to_tab(id);
        }
        self.save();
    }

    fn save(&mut self) {
        let tabs = self.tabs.clone();
        let index = self.open.and_then(|id| self.tab_index(id)).unwrap_or(0);
        io::put(&mut self.host, OPEN_TABS, &tabs);
        io::put(&mut self.host, OPEN_INDEX, &index);
        self.draw();
    }

    fn save_set(&mut self) {
        let tabs = self.tabs.clone();
        io::put(&mut self.host, TAB_SET, &tabs);
        io::toast(&format!("Saved {} tab(s) as the start set", tabs.len()));
    }

    // ----------------------------------------------------------- bookmarks

    fn save_bookmarks(&mut self) {
        let bookmarks = self.bookmarks.clone();
        io::put(&mut self.host, BOOKMARKS, &bookmarks);
        self.draw();
    }

    fn add_bookmark(&mut self, room: &str) {
        let name = self.label(room);
        self.bookmarks.push(Bookmark {
            room: room.to_owned(),
            name,
            ..Bookmark::default()
        });
        io::toast("Bookmarked");
        self.save_bookmarks();
    }

    fn bookmark_mut(&mut self, at: (usize, Option<usize>)) -> Option<&mut Bookmark> {
        let (index, inner) = at;
        let bookmark = self.bookmarks.get_mut(index)?;
        match inner {
            Some(inner) => bookmark.items.get_mut(inner),
            None => Some(bookmark),
        }
    }

    fn bookmark(&self, at: (usize, Option<usize>)) -> Option<&Bookmark> {
        let (index, inner) = at;
        let bookmark = self.bookmarks.get(index)?;
        match inner {
            Some(inner) => bookmark.items.get(inner),
            None => Some(bookmark),
        }
    }

    /// `navigateToBookmark`: apart from the tabs, or in the current tab.
    fn open_bookmark(&mut self, at: (usize, Option<usize>)) {
        let Some(bookmark) = self.bookmark(at).cloned() else {
            return;
        };
        if bookmark.is_folder() {
            self.folder_open = Some(at.0);
            self.draw_folder();
            return;
        }
        if self.setting_on("bookmarks_independent_from_tabs") {
            // The window opened the room already (the strip opens rooms);
            // the next room_selected is this one and leaves the tabs alone.
            self.viewing_bookmark = true;
            self.navigating = Some(bookmark.room.clone());
            if bookmark.room != self.current {
                open_room(&bookmark.room);
            }
            self.draw();
        } else {
            self.channel_switched(&bookmark.room.clone());
        }
    }

    fn delete_bookmark(&mut self, at: (usize, Option<usize>)) {
        match at {
            (index, Some(inner)) => {
                if let Some(folder) = self.bookmarks.get_mut(index)
                    && inner < folder.items.len()
                {
                    folder.items.remove(inner);
                }
            }
            (index, None) => {
                if index < self.bookmarks.len() {
                    self.bookmarks.remove(index);
                }
            }
        }
        self.save_bookmarks();
    }

    /// The dialog that edits a bookmark's name (`EditModal`), or makes a
    /// folder of it.
    fn draw_edit(&self) {
        let Some(at) = self.editing else {
            return;
        };
        let Some(bookmark) = self.bookmark(at) else {
            return;
        };
        let what = if bookmark.is_folder() { "folder" } else { "bookmark" };
        let mut rows = vec![
            ui::row([ui::title(&format!("Edit {what}"))]),
            ui::row([ui::input("name", "Name", &self.edit_name)]),
        ];
        if !bookmark.is_folder() {
            rows.push(ui::row([ui::muted(&format!("Opens {}", self.label(&bookmark.room)))]));
        }
        let mut buttons = vec![ui::danger("delete", "Delete")];
        if !bookmark.is_folder() && at.1.is_none() {
            buttons.push(ui::secondary("to_folder", "Put in a new folder"));
        }
        buttons.push(ui::primary("save", "Save"));
        rows.push(ui::end_buttons(buttons));
        io::dialog(ui::tree(rows));
    }

    /// The dialog that lists a folder's bookmarks (the original's popout).
    fn draw_folder(&self) {
        let Some(index) = self.folder_open else {
            return;
        };
        let Some(folder) = self.bookmarks.get(index) else {
            return;
        };
        let mut rows = vec![ui::row([ui::title(if folder.name.is_empty() {
            "Folder"
        } else {
            folder.name.as_str()
        })])];
        if folder.items.is_empty() {
            rows.push(ui::row([ui::muted("No bookmarks in this folder yet. Bookmark a tab, then edit the bookmark to move it here.")]));
        }
        for (inner, bookmark) in folder.items.iter().enumerate() {
            rows.push(ui::row([
                ui::button(&format!("open.{inner}"), &bookmark.name),
                ui::ghost(&format!("edit.{inner}"), "Edit"),
            ]));
        }
        rows.push(ui::end_buttons([
            ui::secondary("rename", "Rename folder"),
            ui::primary("close", "Close"),
        ]));
        io::dialog(ui::tree(rows));
    }

    fn dialog_act(&mut self, id: &str, value: &str) {
        if id == "name" {
            self.edit_name = value.to_owned();
            return;
        }
        if let Some(at) = self.editing {
            match id {
                "save" => {
                    let name = self.edit_name.trim().to_owned();
                    if let Some(bookmark) = self.bookmark_mut(at) {
                        if !name.is_empty() {
                            bookmark.name = name;
                        }
                    }
                    self.editing = None;
                    io::close_dialog();
                    self.save_bookmarks();
                }
                "delete" => {
                    self.editing = None;
                    io::close_dialog();
                    self.delete_bookmark(at);
                }
                "to_folder" => {
                    if let (index, None) = at
                        && index < self.bookmarks.len()
                    {
                        let bookmark = self.bookmarks.remove(index);
                        let name = self.edit_name.trim().to_owned();
                        self.bookmarks.insert(
                            index,
                            Bookmark {
                                room: String::new(),
                                name: if name.is_empty() { "Folder".into() } else { name },
                                colour: None,
                                items: vec![bookmark],
                            },
                        );
                    }
                    self.editing = None;
                    io::close_dialog();
                    self.save_bookmarks();
                }
                _ => {}
            }
            return;
        }
        if let Some(index) = self.folder_open {
            match id {
                "close" => {
                    self.folder_open = None;
                    io::close_dialog();
                }
                "rename" => {
                    self.folder_open = None;
                    self.edit_name = self.bookmarks.get(index).map(|folder| folder.name.clone()).unwrap_or_default();
                    self.editing = Some((index, None));
                    self.draw_edit();
                }
                other => {
                    if let Some(inner) = other.strip_prefix("open.").and_then(|n| n.parse::<usize>().ok()) {
                        self.folder_open = None;
                        io::close_dialog();
                        self.open_bookmark((index, Some(inner)));
                    } else if let Some(inner) = other.strip_prefix("edit.").and_then(|n| n.parse::<usize>().ok()) {
                        self.folder_open = None;
                        self.edit_name = self
                            .bookmark((index, Some(inner)))
                            .map(|bookmark| bookmark.name.clone())
                            .unwrap_or_default();
                        self.editing = Some((index, Some(inner)));
                        self.draw_edit();
                    }
                }
            }
        }
    }

    // ---------------------------------------------------------------- draw

    /// The strip, as the settings shape it.
    fn draw(&self) {
        if !self.setting_on("show_tab_bar") {
            io::clear_tabs();
            return;
        }
        let unread_tabs = self.setting_on("show_tab_unread_badges");
        let mentions_tabs = self.setting_on("show_tab_mention_badges");
        let unread_active = self.setting_on("show_active_tab_unread_badges");
        let mentions_active = self.setting_on("show_active_tab_mention_badges");
        let expand_selected = self.setting_on("compact_auto_expand_selected");
        let tabs: Vec<HostTab> = self
            .tabs
            .iter()
            .map(|tab| {
                let active = self.open == Some(tab.id) && !self.viewing_bookmark;
                let unread = if active { unread_active } else { unread_tabs };
                let mentions = if active { mentions_active } else { mentions_tabs };
                HostTab {
                    id: format!("{TAB}{}", tab.id),
                    label: self.label(&tab.room),
                    room: Some(tab.room.clone()),
                    compact: tab.compact && !(active && expand_selected),
                    active,
                    unread: (!unread).then_some(false),
                    mentions: (!mentions).then_some(0),
                    ..HostTab::default()
                }
            })
            .collect();
        let bookmarks: Vec<HostTab> = if self.setting_on("show_bookmark_bar") {
            let dot = self.setting_on("bookmark_notification_dot");
            let pills = self.setting_on("show_fav_mention_badges");
            self.bookmarks
                .iter()
                .enumerate()
                .map(|(index, bookmark)| {
                    if bookmark.is_folder() {
                        HostTab {
                            id: format!("{BOOKMARK}{index}"),
                            label: bookmark.name.clone(),
                            icon: Some("folder".into()),
                            tooltip: Some(format!("{} bookmark(s)", bookmark.items.len())),
                            colour: bookmark.colour.clone(),
                            ..HostTab::default()
                        }
                    } else {
                        HostTab {
                            id: format!("{BOOKMARK}{index}"),
                            label: bookmark.name.clone(),
                            room: Some(bookmark.room.clone()),
                            unread: (!dot).then_some(false),
                            mentions: (!pills).then_some(0),
                            ..HostTab::default()
                        }
                    }
                })
                .collect()
        } else {
            Vec::new()
        };
        let mut width = self.host.integer("tab_width_scale").clamp(50, 200) as u16;
        if self.setting_on("wider_tabs_and_bookmarks") {
            width = (u32::from(width) * 4 / 3).min(200) as u16;
        }
        let numbers = if self.setting_on("show_tab_numbers") {
            self.host.string("tab_number_position")
        } else {
            "none".to_owned()
        };
        let strip = TabStrip {
            tabs,
            bookmarks,
            position: Some(self.host.string("tab_bar_position")),
            add_button: Some(true),
            close_buttons: Some(true),
            numbers: Some(numbers),
            opens_rooms: Some(true),
            width_percent: Some(width),
        };
        io::set_tabs(&strip);
    }

    // ---------------------------------------------------------------- acts

    fn tab_menu(&mut self, action: &str, target: &str) {
        if let Some(at) = bookmark_at(target) {
            match action {
                "tab_read" => {
                    if let Some(room) = self.bookmark(at).map(|bookmark| bookmark.room.clone()).filter(|room| !room.is_empty()) {
                        mark_read(&room);
                    }
                }
                "tab_bookmark" => {
                    self.edit_name = self.bookmark(at).map(|bookmark| bookmark.name.clone()).unwrap_or_default();
                    self.editing = Some(at);
                    self.draw_edit();
                }
                "tab_close" => self.delete_bookmark(at),
                "tab_reopen" => self.reopen_closed(),
                "tab_save_set" => self.save_set(),
                _ => io::toast("That is a bookmark: edit or remove it from its menu"),
            }
            return;
        }
        let Some(id) = tab_id(target) else {
            return;
        };
        match action {
            "tab_read" => {
                if let Some(room) = self.tabs.iter().find(|tab| tab.id == id).map(|tab| tab.room.clone()) {
                    mark_read(&room);
                }
            }
            "tab_compact" => self.toggle_compact(id),
            "tab_bookmark" => {
                if let Some(room) = self.tabs.iter().find(|tab| tab.id == id).map(|tab| tab.room.clone()) {
                    self.add_bookmark(&room);
                }
            }
            "tab_close" => self.close_tab(id),
            "tab_close_others" => self.close_others(id),
            "tab_close_right" => self.close_right(id),
            "tab_close_left" => self.close_left(id),
            "tab_reopen" => self.reopen_closed(),
            "tab_save_set" => self.save_set(),
            _ => {}
        }
    }

    fn keybind(&mut self, action: &str) {
        match action {
            "close_tab" if self.setting_on("enable_close_tab_shortcut") => {
                if let Some(id) = self.open {
                    self.close_tab(id);
                }
            }
            "new_tab" if self.setting_on("enable_new_tab_shortcut") => {
                let current = self.current.clone();
                let switch = self.setting_on("always_focus_new_tabs");
                self.create_tab(&current, switch, None, false);
            }
            "next_tab" if self.setting_on("enable_tab_cycle_shortcut") => self.cycle(true),
            "previous_tab" if self.setting_on("enable_tab_cycle_shortcut") => self.cycle(false),
            "reopen_tab" => self.reopen_closed(),
            other => {
                if let Some(number) = other.strip_prefix("tab_").and_then(|n| n.parse::<usize>().ok())
                    && self.setting_on("enable_number_key_switching")
                    && number >= 1
                    && number <= self.host.integer("number_key_switch_count").clamp(1, 9) as usize
                    && let Some(tab) = self.tabs.get(number - 1)
                {
                    let id = tab.id;
                    self.move_to_tab(id);
                }
            }
        }
    }
}

fn open_room(room: &str) {
    io::open_room(room);
}

fn mark_read(room: &str) {
    io::mark_read(room);
}

impl Plugin for ChannelTabs {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        self.bookmarks = self.host.get(BOOKMARKS).unwrap_or_default();
        let saved: Vec<TabState> = self.host.get(OPEN_TABS).unwrap_or_default();
        let set: Vec<TabState> = self.host.get(TAB_SET).unwrap_or_default();
        self.next_id = saved.iter().chain(set.iter()).map(|tab| tab.id).max().unwrap_or(0);
        self.ask_rooms();
        if let Some(HostReturn::Ok(room)) = self.host.ask(method::ROOMS_SELECTED, json!({}), "selected") {
            self.read_room_view(&room);
            self.current = room["id"].as_str().unwrap_or_default().to_owned();
        }
        self.restore();
        self.draw();
        Ok(())
    }

    fn deactivate(&mut self, _ctx: &Context<'_>) -> Result<Option<String>> {
        io::clear_tabs();
        Ok(None)
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        for (tag, reply) in &answers.replies {
            match tag.as_str() {
                "rooms" => {
                    self.read_rooms(reply);
                    self.draw();
                }
                "selected" => {
                    if let HostReturn::Ok(room) = reply {
                        self.read_room_view(room);
                        self.current = room["id"].as_str().unwrap_or_default().to_owned();
                        self.restore();
                    }
                }
                _ => {}
            }
        }
        if answers.touched() {
            self.draw();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if let Event::RoomSelected(_) = &event {
            let payload = event.payload().clone();
            self.read_room_view(&payload);
            let room = payload["id"].as_str().unwrap_or_default().to_owned();
            if room.is_empty() {
                return Ok(());
            }
            let first = self.current.is_empty();
            self.current = room.clone();
            if first || !self.restored {
                self.restore();
                return Ok(());
            }
            if self.navigating.take().as_deref() == Some(room.as_str()) {
                // This plugin asked for it: a tab's click or a close.
                self.draw();
                return Ok(());
            }
            self.channel_switched(&room);
            self.draw();
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::TabSelect { id, bookmark } => {
                if bookmark {
                    if let Some(at) = bookmark_at(&id) {
                        self.open_bookmark(at);
                    }
                } else if let Some(tab) = tab_id(&id) {
                    // The window opened the room already; the tab follows.
                    if let Some(room) = self.tabs.iter().find(|held| held.id == tab).map(|held| held.room.clone()) {
                        self.navigating = Some(room);
                    }
                    self.move_to_tab(tab);
                    self.save();
                }
            }
            Input::TabClose { id } => {
                if let Some(tab) = tab_id(&id) {
                    self.close_tab(tab);
                } else if let Some(at) = bookmark_at(&id) {
                    self.delete_bookmark(at);
                }
            }
            Input::TabReorder { id, to } => {
                if let Some(tab) = tab_id(&id) {
                    self.reorder(tab, to);
                }
            }
            Input::TabAdd {} => {
                let current = self.current.clone();
                let switch = self.setting_on("always_focus_new_tabs");
                self.create_tab(&current, switch, None, false);
            }
            Input::Menu { action, target } if action == "open_tab" => {
                if let Some(room) = room_of_target(&target) {
                    let switch = self.setting_on("open_in_new_tab_auto_switch");
                    self.create_tab(&room, switch, None, true);
                }
            }
            Input::Menu { action, target } if action.starts_with("tab_") => self.tab_menu(&action, &target),
            Input::Keybind { action } => self.keybind(&action),
            Input::Widget { slot, id, value, .. } if slot == "dialog" => self.dialog_act(&id, &value),
            Input::Dismissed { slot } if slot == "dialog" => {
                self.editing = None;
                self.folder_open = None;
            }
            _ => {}
        }
    }
}

yapfast_plugin!(ChannelTabs);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_parses_and_stays_within_the_limits() {
        let manifest: Value = yapfast_pdk::json::from_str(MANIFEST).expect("the manifest is JSON");
        let settings = manifest["settings"].as_array().expect("settings");
        assert!(settings.len() <= 64, "{} settings", settings.len());
        assert_eq!(manifest["keybinds"].as_array().map(Vec::len), Some(14));
    }

    #[test]
    fn strip_ids_name_tabs_and_bookmarks() {
        assert_eq!(tab_id("t12"), Some(12));
        assert_eq!(tab_id("b1"), None);
        assert_eq!(bookmark_at("b3"), Some((3, None)));
        assert_eq!(bookmark_at("b3.2"), Some((3, Some(2))));
        assert_eq!(bookmark_at("t3"), None);
    }

    #[test]
    fn a_menu_target_names_a_room() {
        assert_eq!(room_of_target("discord:1:2"), Some("discord:1:2".into()));
        assert_eq!(room_of_target("discord:@me:9"), Some("discord:@me:9".into()));
        assert_eq!(room_of_target("1600000000000000001"), None);
    }
}
