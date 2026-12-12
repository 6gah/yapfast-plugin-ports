//! A few notifications one over another, drawn as Yapfast's own list rows
//! (flat, a divider between): the author's round avatar, a title and a muted
//! line under it (the server and channel first, when it came from one) that a
//! click anywhere on opens the message. Also the names of the rooms they came
//! from. Shared by the notification ports as a copy.
// A shared copy: not every port uses every part of it.
#![allow(dead_code)]

use std::collections::HashMap;

use kit::ui;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::wire::method;

/// The author's avatar's side: every picture here is a round avatar of this
/// size, as Yapfast's own lists draw one.
const AVATAR: u32 = 40;

#[derive(Clone, Debug)]
pub struct Entry {
    pub n: u64,
    pub at: u64,
    pub shown: Shown,
    pub room: String,
    pub message: String,
}

/// What one notification shows: an optional header (the server's words,
/// shown as the first muted line), the author's avatar (an `https://`
/// address, or empty), a title, and one plain line under it.
#[derive(Clone, Debug, Default)]
pub struct Shown {
    pub header: Option<(String, String)>,
    pub picture: String,
    pub name: String,
    pub line: String,
}

/// Only an `https://` picture, else none.
pub fn picture(address: Option<&str>) -> String {
    address.filter(|address| address.starts_with("https://")).unwrap_or_default().to_owned()
}

impl Shown {
    pub fn new(avatar: Option<&str>, name: &str, line: String) -> Self {
        Shown { header: None, picture: picture(avatar), name: name.to_owned(), line }
    }

    /// A notification titled as Vencord's card is; drawn like the others.
    pub fn card(avatar: Option<&str>, title: &str, line: String) -> Self {
        Shown::new(avatar, title, line)
    }
}

#[derive(Default)]
pub struct Stack {
    entries: Vec<Entry>,
    next: u64,
    names: HashMap<String, String>,
    /// Servers' names and icons by id, from `servers.list`.
    servers: HashMap<String, (String, String)>,
    /// Whether `servers.list` was asked for, and whether it answered.
    pub servers_asked: bool,
    pub servers_answered: bool,
}

impl Stack {
    pub fn room_name(&self, room: &str) -> Option<&String> {
        self.names.get(room)
    }

    /// `servers.list`'s answer: each server's name and icon.
    pub fn remember_servers(&mut self, answer: &Value) {
        for server in answer.as_array().into_iter().flatten() {
            if let (Some(id), Some(name)) = (server["id"].as_str(), server["name"].as_str()) {
                let id = kit::text::server_id(id);
                self.servers.insert(id.to_owned(), (name.to_owned(), picture(server["icon"].as_str())));
            }
        }
    }

    /// The name and icon of the server `room` is in, when known.
    pub fn server_of(&self, room: &str) -> Option<&(String, String)> {
        let (server, _) = kit::text::room_parts(room)?;
        self.servers.get(server)
    }

    pub fn remember_room(&mut self, room: &str, name: &str) {
        if self.names.len() > 400 {
            self.names.clear();
        }
        self.names.insert(room.to_owned(), name.to_owned());
    }

    /// Adds a toast; the oldest go when there are more than `most`.
    pub fn push(&mut self, at: u64, shown: Shown, room: &str, message: &str, most: usize) {
        self.next += 1;
        self.entries.push(Entry { n: self.next, at, shown, room: room.to_owned(), message: message.to_owned() });
        let over = self.entries.len().saturating_sub(most.max(1));
        self.entries.drain(..over);
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Draws the toasts that are still young, newest at the bottom.
    pub fn draw(&mut self, now: u64, keep_ms: u64) {
        self.entries.retain(|entry| now.saturating_sub(entry.at) < keep_ms);
        if self.entries.is_empty() {
            ui::clear_slot("toast");
            return;
        }
        let mut rows: Vec<Value> = Vec::new();
        for entry in &self.entries {
            let shown = &entry.shown;
            if !rows.is_empty() {
                rows.push(ui::row([ui::divider()]));
            }
            // One flat list row as Yapfast's own lists draw, the picture's
            // box kept while an avatar loads or when there is none (the
            // name's initial). A server's message has "Server › #channel" as
            // the first muted line over the message.
            let sub = match &shown.header {
                Some((_, words)) if !shown.line.is_empty() => format!("{words}\n{}", shown.line),
                Some((_, words)) => words.clone(),
                None => shown.line.clone(),
            };
            let mut message = ui::list_choice(&format!("open.{}", entry.n), &shown.picture, &shown.name, &sub, true, false);
            message["width"] = json!(AVATAR);
            rows.push(ui::row([message]));
        }
        ui::set_slot("toast", ui::tree(rows));
    }

    /// Opens the message a notification is about, for a click on it.
    pub fn open(&self, id: &str) -> bool {
        let Some(n) = id.strip_prefix("open.").and_then(|n| n.parse::<u64>().ok()) else {
            return false;
        };
        if let Some(entry) = self.entries.iter().find(|entry| entry.n == n && !entry.room.is_empty()) {
            kit::post(method::MESSAGES_JUMP_TO, json!({ "room": entry.room, "message": entry.message }));
        }
        true
    }
}
