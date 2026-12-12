//! ViewRaw: View raw rows on the menus of messages, people, profiles,
//! conversations, servers and roles, and a button on a message's hover bar.
//!
//! Re-implemented from the behaviour of Vencord's and Equicord's ViewRaw
//! (GPL-3.0); the raw data is what Yapfast holds, not Discord's own objects.

use kit::text::{discord_id, role_target, room_parts};
use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// A code cell holds 4096 bytes; the dialog shows this many cells at most.
const CELL_BYTES: usize = 3900;
const MAX_CELLS: usize = 24;

/// Fields the original strips from a person.
const SENSITIVE: [&str; 6] = ["email", "phone", "storeCountry", "store_country", "personalConnectionId", "personal_connection_id"];
/// Fields a message logger adds to a message.
const LOGGER: [&str; 5] = ["editHistory", "edit_history", "deleted", "firstEditTimestamp", "first_edit_timestamp"];

#[derive(Default)]
struct ViewRaw {
    host: Host,
    room: String,
    /// Bumped by every open, so a late answer for an older one is dropped.
    open: u32,
    /// "Message", "User", "Profile", "Channel", "Server" or "Role".
    kind: String,
    data: Value,
    /// A message's raw text, shown above its data.
    content: Option<String>,
    /// Whether the dialog is up for this open.
    shown: bool,
    /// The role asked for, inside the server's details.
    role: String,
}

/// Removes `keys` from an object and, one level down, from `author`.
fn strip(value: &mut Value, keys: &[&str]) {
    if let Some(object) = value.as_object_mut() {
        for key in keys {
            object.remove(*key);
        }
    }
}

/// `data` as Discord writes it, for the text a person reads and copies: Yapfast's
/// `d:<snowflake>` and `discord:<server>:<channel>` ids are bare snowflakes, and a
/// message's `room` is Discord's `channel_id` (with a `guild_id` for a server's).
/// In place, and the same again on what it already changed.
pub fn canonical(data: &mut Value) {
    match data {
        Value::Array(items) => items.iter_mut().for_each(canonical),
        Value::Object(object) => {
            if let Some(room) = object.get("room").and_then(Value::as_str).filter(|room| room.starts_with("discord:")).map(str::to_owned) {
                object.remove("room");
                if let Some((server, channel)) = room_parts(&room) {
                    object.insert("channel_id".to_owned(), json!(channel));
                    if server != "@me" {
                        object.insert("guild_id".to_owned(), json!(server));
                    }
                }
            }
            for (key, value) in object.iter_mut() {
                match (key.as_str(), value.as_str().map(bare_id)) {
                    ("id" | "reply_to" | "message", Some(id)) => *value = json!(id),
                    _ => canonical(value),
                }
            }
        }
        _ => {}
    }
}

/// An id without Yapfast's prefix: `d:<id>` and `discord:<id>` are the snowflake, a room's is its channel's.
fn bare_id(id: &str) -> String {
    if let Some((_, channel)) = room_parts(id).filter(|_| id.starts_with("discord:")) {
        return channel.to_owned();
    }
    id.strip_prefix("discord:").or_else(|| id.strip_prefix("d:")).unwrap_or(id).to_owned()
}

/// The text cut into pieces a code cell can hold, at line ends where it can,
/// with a last line saying so when it was cut short.
pub fn chunks(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut cut = false;
    'lines: for line in text.split('\n') {
        let mut rest = line;
        loop {
            let room = CELL_BYTES.saturating_sub(current.len() + 1);
            if rest.len() <= room {
                if !current.is_empty() {
                    current.push('\n');
                }
                current.push_str(rest);
                break;
            }
            if !current.is_empty() && rest.len() <= CELL_BYTES {
                out.push(std::mem::take(&mut current));
                continue;
            }
            // A line longer than a cell: split it at a character's end.
            let room = if current.is_empty() { CELL_BYTES } else { room };
            let mut end = room.min(rest.len());
            while end > 0 && !rest.is_char_boundary(end) {
                end -= 1;
            }
            if end == 0 {
                out.push(std::mem::take(&mut current));
                continue;
            }
            if !current.is_empty() {
                current.push('\n');
            }
            current.push_str(&rest[..end]);
            out.push(std::mem::take(&mut current));
            rest = &rest[end..];
        }
        if out.len() >= MAX_CELLS {
            cut = true;
            break 'lines;
        }
    }
    if !current.is_empty() && out.len() < MAX_CELLS {
        out.push(current);
    } else if !current.is_empty() {
        cut = true;
    }
    if cut {
        out.truncate(MAX_CELLS);
        out.push("… cut short here: Copy has all of it".to_owned());
    }
    out
}

impl ViewRaw {
    /// The open conversation: the last one selected (a plugin that starts with one
    /// open hears of it first, with `start: true`).
    fn open_room(&mut self) -> String {
        self.room.clone()
    }

    fn json(&self) -> String {
        // serde_json keeps keys alphabetical, as the original's Sort Keys does.
        json::to_string_pretty(&self.data).unwrap_or_default()
    }

    fn page(&self) {
        let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
        let mut rows = ui::group("Message toolbar", [form(&["hover_button", "click_method"])]);
        rows.extend(ui::group("Menu rows", [form(&["message_menu", "user_menu", "profile_menu", "channel_menu", "server_menu", "role_menu"])]));
        rows.extend(ui::group("Data", [form(&["strip_sensitive_data"])]));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn draw_button(&self) {
        if self.host.boolean("hover_button") {
            let (icon, label) = if self.host.string("click_method") == "copy" {
                ("copy", "Copy raw content")
            } else {
                ("code", "View raw")
            };
            ui::set_slot("message.actions", ui::tree([ui::row([ui::tip(ui::icon_button("raw", icon, label), label)])]));
        } else {
            ui::clear_slot("message.actions");
        }
    }

    fn show(&mut self) {
        self.shown = true;
        canonical(&mut self.data);
        let json = self.json();
        let mut rows = vec![ui::row([ui::title(&format!("Raw {} Data", self.kind))])];
        if let Some(content) = self.content.as_ref().filter(|c| !c.is_empty()) {
            rows.push(ui::row([ui::caption("Message Content")]));
            rows.extend(chunks(content).iter().map(|c| ui::row([ui::code(c)])));
            rows.push(ui::row([ui::caption("Message Data")]));
        }
        rows.extend(chunks(&json).iter().map(|c| ui::row([ui::code(c)])));
        let mut buttons = vec![ui::secondary("copy_data", &format!("Copy {} Data", self.kind))];
        if self.content.as_ref().is_some_and(|c| !c.is_empty()) {
            buttons.push(ui::secondary("copy_content", "Copy raw content"));
        }
        rows.push(ui::end_buttons(buttons));
        ui::dialog(ui::tree(rows));
    }

    fn fail(&self, what: &str) {
        ui::toast(&format!("Couldn't read the raw data of {what}"));
    }

    fn reset(&mut self, kind: &str) {
        self.open += 1;
        self.kind = kind.to_owned();
        self.data = Value::Null;
        self.content = None;
        self.shown = false;
        self.role.clear();
    }

    fn ask(&mut self, method: &str, payload: Value, part: &str) {
        let tag = format!("{}:{part}", self.open);
        if let Some(answer) = self.host.ask(method, payload, &tag) {
            self.reply(&tag, answer);
        }
    }

    /// A message by its menu's subject; `copy` copies its text instead of
    /// showing it.
    fn message(&mut self, target: &str, copy: bool) {
        self.reset("Message");
        let room = self.open_room();
        self.ask(method::MESSAGES_GET, json!({ "room": room, "message": target }), if copy { "copy" } else { "message" });
    }

    fn start(&mut self, action: &str, target: &str) {
        let strip_server = |room: &str| room_parts(room).map(|(server, _)| server.to_owned()).filter(|s| s != "@me");
        match action {
            "message" => self.message(target, false),
            "message_copy" => self.message(target, true),
            "user" => {
                self.reset("User");
                self.ask(method::PEOPLE_GET, json!({ "person": target }), "user");
            }
            "profile" => {
                self.reset("Profile");
                let mut payload = json!({ "person": target });
                let room = self.open_room();
                if let Some(server) = strip_server(&room) {
                    payload["server"] = json!(server);
                }
                self.ask(method::PEOPLE_PROFILE, payload, "profile");
            }
            "channel" => {
                self.reset("Channel");
                self.ask(method::ROOMS_GET, json!({ "room": target }), "channel");
            }
            "server" => {
                self.reset("Server");
                let id = discord_id(target).unwrap_or(target).to_owned();
                self.ask(method::SERVERS_LIST, json!({}), &format!("server:{id}"));
                self.ask(method::SERVERS_DETAILS, json!({ "server": id }), "details");
            }
            "role" => {
                self.reset("Role");
                let (server, role) = role_target(target);
                self.role = discord_id(role).unwrap_or(role).to_owned();
                match server {
                    Some(server) => {
                        let server = discord_id(server).unwrap_or(server).to_owned();
                        self.ask(method::SERVERS_DETAILS, json!({ "server": server }), "role");
                    }
                    None => ui::toast("Open the role from a server to view its raw data"),
                }
            }
            _ => {}
        }
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        let Some((generation, part)) = tag.split_once(':') else { return };
        if generation.parse::<u32>().ok() != Some(self.open) {
            return;
        }
        let HostReturn::Ok(mut value) = answer else {
            if !self.shown {
                self.fail(&format!("that {}", self.kind.to_lowercase()));
            }
            return;
        };
        if value.is_null() {
            if !self.shown {
                self.fail(&format!("that {}", self.kind.to_lowercase()));
            }
            return;
        }
        let strip_private = self.host.boolean("strip_sensitive_data");
        match part {
            "message" | "copy" => {
                strip(&mut value, &LOGGER);
                if strip_private && let Some(author) = value.get_mut("author") {
                    strip(author, &SENSITIVE);
                }
                let raw = value["body_raw"].as_str().filter(|b| !b.is_empty()).or(value["body"].as_str()).unwrap_or_default().to_owned();
                if part == "copy" {
                    // Equicord's copyMessage: an empty message can't be copied.
                    if raw.is_empty() {
                        ui::toast("Can't copy empty message.");
                    } else {
                        kit::post(method::CLIPBOARD_WRITE, json!({ "text": raw }));
                        ui::toast_icon("Content copied to clipboard!", "check");
                    }
                    return;
                }
                self.content = Some(raw);
                self.data = value;
            }
            "user" | "profile" => {
                if strip_private {
                    strip(&mut value, &SENSITIVE);
                }
                self.data = value;
            }
            "channel" => self.data = value,
            "details" => {
                // The server's roles, emojis and stickers join its entry.
                if !self.data.is_object() {
                    self.data = json!({});
                }
                if let (Some(into), Some(from)) = (self.data.as_object_mut(), value.as_object()) {
                    for (key, item) in from {
                        into.insert(key.clone(), item.clone());
                    }
                }
            }
            "role" => {
                let Some(found) = value["roles"].as_array().and_then(|all| all.iter().find(|r| r["id"].as_str() == Some(self.role.as_str()))) else {
                    self.fail("that role");
                    return;
                };
                self.data = found.clone();
            }
            other => {
                let Some(id) = other.strip_prefix("server:") else { return };
                let Some(found) = value.as_array().and_then(|all| all.iter().find(|s| s["id"].as_str() == Some(id))) else {
                    if !self.shown {
                        self.fail("that server");
                    }
                    return;
                };
                let mut merged = found.clone();
                if let (Some(into), Some(old)) = (merged.as_object_mut(), self.data.as_object()) {
                    for (key, item) in old {
                        into.insert(key.clone(), item.clone());
                    }
                }
                self.data = merged;
            }
        }
        self.show();
    }
}

impl Plugin for ViewRaw {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.draw_button();
        self.page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            self.draw_button();
            self.page();
        }
        for (tag, answer) in answers.replies {
            self.reply(&tag, answer);
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if let Event::RoomSelected(_) = &event {
            self.room = event.room().unwrap_or_default().to_owned();
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } => self.start(&action, &target),
            Input::Widget { slot, id, subject, .. } if slot == "message.actions" && id == "raw" => {
                let copy = self.host.string("click_method") == "copy";
                self.message(&subject, copy);
            }
            Input::Widget { slot, id, .. } if slot == "settings.page" => {
                if id == "#opened" {
                    self.page();
                }
            }
            Input::Widget { slot, id, .. } if slot == "dialog" => match id.as_str() {
                "copy_data" if !self.data.is_null() => {
                    kit::post(method::CLIPBOARD_WRITE, json!({ "text": self.json() }));
                    ui::toast_icon(&format!("{} data copied to clipboard!", self.kind), "check");
                }
                "copy_content" => {
                    if let Some(content) = &self.content {
                        kit::post(method::CLIPBOARD_WRITE, json!({ "text": content }));
                        ui::toast_icon("Content copied to clipboard!", "check");
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
}

yapfast_plugin!(ViewRaw);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunks_fit_a_cell() {
        assert_eq!(chunks("a\nb"), vec!["a\nb".to_owned()]);
        let long = (0..20000).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n");
        let pieces = chunks(&long);
        assert!(pieces.len() > 1 && pieces.iter().all(|p| p.len() <= 4096));
        assert!(pieces.last().unwrap().contains("cut short"));
        let wide = "é".repeat(5000);
        let pieces = chunks(&wide);
        assert!(pieces.iter().all(|p| p.len() <= 4096) && pieces.concat().starts_with('é'));
    }

    #[test]
    fn ids_are_bare_snowflakes() {
        let message = json!({
            "id": "d:1400000000000000001", "room": "discord:1300000000000000001:1300000000000000002",
            "author": { "id": "1206166457415639041", "name": "ada" },
            "attachments": [{ "id": "d:1400000000000000001:0" }]
        });
        assert_eq!(
            {
                let mut shown = message.clone();
                canonical(&mut shown);
                shown
            },
            json!({
                "id": "1400000000000000001", "channel_id": "1300000000000000002", "guild_id": "1300000000000000001",
                "author": { "id": "1206166457415639041", "name": "ada" },
                "attachments": [{ "id": "1400000000000000001:0" }]
            })
        );
        let mut channel = json!({ "id": "discord:1300000000000000001:1300000000000000002", "server": "1300000000000000001" });
        canonical(&mut channel);
        assert_eq!(channel["id"], "1300000000000000002");
        let mut dm = json!({ "room": "discord:@me:5" });
        canonical(&mut dm);
        assert_eq!(dm, json!({ "channel_id": "5" }));
    }

    #[test]
    fn strips_private_fields() {
        let mut person = json!({ "id": "1", "email": "a@b.c", "phone": "1" });
        strip(&mut person, &SENSITIVE);
        assert_eq!(person, json!({ "id": "1" }));
    }
}
