//! Expression Manager: emoji and stickers cloned to your servers, and saved.
//!
//! Re-implemented from the behaviour of Vencord's ExpressionManager (once
//! EmoteCloner; GPL-3.0); no code of it is used. A reaction's, a sticker's or
//! a picture's menu opens a small dialog: the picture is read through Yapfast
//! (`media.get`, Discord's own files through its own session), the name can be
//! changed, and a click on one of your servers adds it there with
//! `discord.add_emoji` or `discord.add_sticker`, which Yapfast refuses where
//! the account can't add expressions. The same dialog saves the file and
//! copies or opens its link.

use std::collections::BTreeMap;

use kit::text::{discord_id, room_parts};
use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::base64;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// Discord's caps: an emoji at 256 KiB, a sticker at 512 KiB.
const EMOJI_BYTES: usize = 256 << 10;
const STICKER_BYTES: usize = 512 << 10;
/// How long after a click a save still counts as the person's.
const GESTURE_MS: u64 = 4_500;
/// Servers drawn as buttons in the dialog.
const MOST_SERVERS: usize = 120;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Emoji,
    Sticker,
}

/// A custom emoji from its key: `name:id` (how the host names one, with whether
/// it moves in the menu input), `<:name:id>` or `<a:name:id>`; `None` for a
/// Unicode one.
pub fn custom_emoji(key: &str) -> Option<(String, String, bool)> {
    let emoji = yapfast_pdk::discord::Emoji::parse(key)?;
    let id = emoji.id?;
    Some((id, emoji.name.split('~').next().unwrap_or(&emoji.name).to_owned(), emoji.animated))
}

pub fn emoji_file(id: &str, animated: bool) -> String {
    yapfast_pdk::discord::emoji_url(id, animated)
}

pub fn emoji_link(id: &str, animated: bool) -> String {
    format!("{}?size=128&quality=lossless", emoji_file(id, animated))
}

pub fn sticker_file(id: &str, ext: &str) -> String {
    format!("https://media.discordapp.net/stickers/{id}.{ext}")
}

pub fn sticker_link(id: &str) -> String {
    format!("{}?size=512&lossless=true", sticker_file(id, "png"))
}

/// What a file is, from its first bytes: `png`, `gif`, `jpg`, `webp`, or
/// `json` for a Lottie sticker, which Discord's upload doesn't take.
pub fn sniff(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if bytes.starts_with(b"GIF8") {
        Some("gif")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("webp")
    } else if bytes.iter().find(|b| !b.is_ascii_whitespace()) == Some(&b'{') {
        Some("json")
    } else {
        None
    }
}

/// A name Discord takes for an emoji: letters, digits and `_`, 2 to 32 of them.
pub fn emoji_name(name: &str) -> String {
    let mut out: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).take(32).collect();
    while out.chars().count() < 2 {
        out.push('_');
    }
    out
}

/// A sticker's name: 2 to 30 characters.
pub fn sticker_name(name: &str) -> String {
    let mut out: String = name.trim().chars().take(30).collect();
    while out.chars().count() < 2 {
        out.push('_');
    }
    out
}

/// A file's name without its extension, as a name to start from.
pub fn stem(file: &str) -> String {
    let file = file.split(['?', '#']).next().unwrap_or(file);
    let file = file.rsplit('/').next().unwrap_or(file);
    file.rsplit_once('.').map(|(stem, _)| stem).unwrap_or(file).to_owned()
}

#[derive(Clone, Debug, Default)]
struct Job {
    kind: Option<Kind>,
    title: String,
    /// Addresses to read, the first that answers with a picture wins.
    tries: Vec<String>,
    link: String,
    name: String,
    tags: String,
    description: String,
    bytes: Option<Vec<u8>>,
    ext: String,
    status: String,
    busy: bool,
    save_wanted: bool,
    /// The server a clone went to, for the answer's words.
    target: String,
}

/// A server's initials, as Discord draws a server with no icon.
pub fn acronym(name: &str) -> String {
    name.split_whitespace().filter_map(|word| word.chars().next()).take(6).collect()
}

/// Administrator, Manage Guild Expressions and Create Guild Expressions, in
/// the permission bits Discord writes.
const ADMINISTRATOR: u64 = 1 << 3;
const MANAGE_EXPRESSIONS: u64 = 1 << 30;
const CREATE_EXPRESSIONS: u64 = 1 << 43;

/// Whether a server's permission bits (a decimal string) let the account add
/// emoji and stickers there; none when they're missing or aren't a number.
pub fn may_add_expressions(permissions: &str) -> Option<bool> {
    let bits: u64 = permissions.trim().parse().ok()?;
    Some(bits & (ADMINISTRATOR | MANAGE_EXPRESSIONS | CREATE_EXPRESSIONS) != 0)
}

/// A server's icon at a size for a tile, when it is a picture on Discord's CDN.
pub fn icon_address(icon: &str) -> Option<String> {
    let lower = icon.to_ascii_lowercase();
    if !(lower.starts_with("https://cdn.discordapp.com/") || lower.starts_with("https://media.discordapp.net/")) || icon.len() > 2000 {
        return None;
    }
    Some(format!("{}?size=64", icon.split(['?', '#']).next().unwrap_or(icon)))
}

#[derive(Default)]
struct Manager {
    host: Host,
    job: Job,
    room: String,
    servers: Vec<(String, String)>,
    /// Each server's icon (a picture on Discord's CDN), and whether the
    /// account's permissions there let it add expressions, as `servers.list` says.
    icons: BTreeMap<String, String>,
    may_add: BTreeMap<String, bool>,
    names: BTreeMap<String, String>,
    asked_at: u64,
    /// A dialog of `files.save` is open.
    saving: bool,
    /// The clone dialog is on screen; once closed, late answers don't reopen it.
    shown: bool,
}

impl Manager {
    fn toast(&self, text: &str) {
        if self.host.boolean("toasts") {
            ui::toast(text);
        }
    }

    fn ask(&mut self, method: &str, payload: Value, tag: &str) {
        if let Some(answer) = self.host.ask(method, payload, tag) {
            self.reply(tag, answer);
        }
    }

    /// The servers of a `servers.list` answer, by name; their icons and
    /// whether the account may add expressions there are kept beside.
    fn learn_servers(&mut self, list: &[Value]) -> Vec<(String, String)> {
        let mut servers: Vec<(String, String)> = Vec::new();
        for server in list {
            let Some(id) = server["id"].as_str() else { continue };
            if let Some(icon) = server["icon"].as_str().and_then(icon_address) {
                self.icons.insert(id.to_owned(), icon);
            }
            if let Some(may) = server["permissions"].as_str().and_then(may_add_expressions) {
                self.may_add.insert(id.to_owned(), may);
            }
            servers.push((id.to_owned(), server["name"].as_str().unwrap_or("Server").to_owned()));
        }
        servers.sort_by_key(|(_, name)| name.to_lowercase());
        servers
    }

    /// Servers in the order the dialog shows them.
    fn ordered_servers(&self) -> Vec<(String, String)> {
        let mut servers = self.servers.clone();
        if self.host.boolean("last_first")
            && let Some(last) = self.host.get::<String>("last")
            && let Some(at) = servers.iter().position(|(id, _)| *id == last)
        {
            let server = servers.remove(at);
            servers.insert(0, server);
        }
        servers
    }

    fn start(&mut self, job: Job) {
        self.asked_at = kit::now_ms();
        self.job = job;
        self.shown = true;
        self.job.busy = true;
        self.job.status = "Reading the picture…".to_owned();
        if self.servers.is_empty() {
            self.ask(method::SERVERS_LIST, json!({}), "servers");
        }
        self.draw();
        self.fetch_next();
    }

    fn fetch_next(&mut self) {
        if self.job.tries.is_empty() {
            self.job.busy = false;
            if self.job.bytes.is_none() && !self.job.status.starts_with("Couldn't") && !self.job.status.contains("Lottie") {
                self.job.status = "Couldn't read the picture.".to_owned();
            }
            self.draw();
            return;
        }
        let url = self.job.tries.remove(0);
        self.ask(method::MEDIA_GET, json!({ "url": url }), "media");
    }

    fn got_media(&mut self, answer: HostReturn) {
        let bytes = match answer {
            HostReturn::Ok(value) => value["bytes_base64"].as_str().and_then(base64::decode),
            HostReturn::Denied { reason } | HostReturn::Error { message: reason } => {
                self.job.status = format!("Couldn't read the picture: {reason}");
                None
            }
            _ => None,
        };
        let Some(bytes) = bytes else { return self.fetch_next() };
        let cap = if self.job.kind == Some(Kind::Sticker) { STICKER_BYTES } else { EMOJI_BYTES };
        match sniff(&bytes) {
            Some("json") => {
                self.job.tries.clear();
                self.job.status = "This is a Lottie sticker (an animation Discord draws itself); Discord's upload takes PNG, APNG and GIF only.".to_owned();
                return self.fetch_next();
            }
            Some("webp") | None => {
                self.job.status = "That file isn't a PNG, JPEG or GIF, which is what Discord takes.".to_owned();
                return self.fetch_next();
            }
            Some(ext) if bytes.len() > cap => {
                self.job.status = format!(
                    "The {} is {} KB; Discord takes {} up to {} KB.",
                    ext.to_uppercase(),
                    bytes.len().div_ceil(1024),
                    if cap == EMOJI_BYTES { "emoji" } else { "stickers" },
                    cap / 1024
                );
                // A smaller copy from Discord's own resizing, where there is one to ask for.
                return self.fetch_next();
            }
            Some(ext) => {
                self.job.ext = ext.to_owned();
                self.job.status = format!("{}, {} KB. Pick a server to add it to.", ext.to_uppercase(), bytes.len().div_ceil(1024));
                self.job.bytes = Some(bytes);
                self.job.tries.clear();
                self.job.busy = false;
            }
        }
        if self.job.save_wanted {
            self.job.save_wanted = false;
            if kit::now_ms().saturating_sub(self.asked_at) <= GESTURE_MS {
                self.save();
            } else {
                self.job.status.push_str(" Press Save file again.");
            }
        }
        self.draw();
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        match tag {
            "media" => self.got_media(answer),
            "servers" => match answer {
                HostReturn::Ok(value) => {
                    self.servers = self.learn_servers(value.as_array().map_or(&[], Vec::as_slice));
                    self.draw();
                }
                // A Yapfast from before `servers.list`: servers by their rooms.
                HostReturn::Unsupported => self.ask(method::ROOMS_LIST, json!({ "limit": 400 }), "rooms"),
                _ => {}
            },
            "rooms" => {
                if let HostReturn::Ok(Value::Array(rooms)) = answer {
                    let mut servers: Vec<(String, String)> = Vec::new();
                    for room in &rooms {
                        let Some(server) = room["server"].as_str().filter(|s| *s != "@me") else { continue };
                        if servers.iter().any(|(id, _)| id == server) {
                            continue;
                        }
                        let channels: Vec<String> = rooms.iter().filter(|r| r["server"] == server).filter_map(|r| r["name"].as_str()).take(2).map(|n| format!("#{n}")).collect();
                        servers.push((server.to_owned(), format!("Server · {}", channels.join(", "))));
                    }
                    self.servers = servers;
                    self.draw();
                }
            }
            "message" => {
                let HostReturn::Ok(message) = answer else {
                    self.job.busy = false;
                    self.job.status = "Couldn't read that message.".to_owned();
                    return self.draw();
                };
                let index: usize = self.job.link.parse().unwrap_or(0);
                let file = &message["attachments"][index];
                let address = file["media"].as_str().or(file["url"].as_str()).unwrap_or_default().to_owned();
                if address.is_empty() {
                    self.job.busy = false;
                    self.job.status = "That picture has no address Yapfast can read.".to_owned();
                    return self.draw();
                }
                let name = file["name"].as_str().map(stem).unwrap_or_else(|| "picture".to_owned());
                self.job.name = if self.job.kind == Some(Kind::Emoji) { emoji_name(&name) } else { sticker_name(&name) };
                self.job.link = address.clone();
                self.job.tries = vec![address];
                self.fetch_next();
            }
            "added" => {
                let (ok, words) = match answer {
                    HostReturn::Ok(_) => (true, format!("Successfully cloned {} to {}!", self.job.name, self.job.target)),
                    HostReturn::Denied { reason } | HostReturn::Error { message: reason } => (false, format!("Failed to clone: {reason}")),
                    _ => (false, "Failed to clone: this Yapfast can't add emoji or stickers".to_owned()),
                };
                self.job.busy = false;
                // The toast says it; the dialog (still asking for a name and a
                // server) says it too only when toasts are off.
                self.job.status = if ok && self.host.boolean("toasts") { String::new() } else { words.clone() };
                if ok {
                    self.toast(&words);
                } else {
                    ui::toast(&words);
                }
                self.draw();
            }
            "saved" => {
                self.saving = false;
                match answer {
                    HostReturn::Ok(value) if value["saved"] == true => self.toast(&format!("Saved {}", value["name"].as_str().unwrap_or("the file"))),
                    HostReturn::Ok(_) => {}
                    HostReturn::Denied { reason } | HostReturn::Error { message: reason } => ui::toast(&format!("Couldn't save: {reason}")),
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn draw(&self) {
        let job = &self.job;
        let Some(kind) = job.kind else { return };
        if !self.shown {
            return;
        }
        // As the original's clone modal: the picture (24 px) beside "Clone
        // <name>", "Custom Name" over its field, then the servers it can go
        // to as round icons, a click cloning there.
        // The first row is a lone title, which the window promotes to the dialog's title; the
        // picture follows it on its own row.
        let mut rows = vec![ui::row([ui::title(&job.title)])];
        if job.link.starts_with("https://") && !job.link.contains(".json") {
            let mut picture = ui::image(&job.link, "");
            picture["width"] = json!(32);
            picture["height"] = json!(32);
            rows.push(ui::row([picture]));
        }
        if job.busy {
            rows.push(ui::row([ui::spinner(&job.status)]));
        } else if !job.status.is_empty() {
            rows.push(ui::row([ui::muted(&job.status)]));
        }
        rows.push(ui::row([ui::caption("Custom Name")]));
        rows.push(ui::row([ui::input("name", if kind == Kind::Emoji { "2 to 32 letters, digits or _" } else { "2 to 30 characters" }, &job.name)]));
        if kind == Kind::Sticker {
            rows.push(ui::row([ui::input("tags", "Related emoji", &job.tags), ui::input("description", "Description (optional)", &job.description)]));
        }
        let ready = job.bytes.is_some();
        let servers = self.ordered_servers();
        if servers.is_empty() {
            rows.push(ui::row([ui::spinner("Your servers are loading")]));
        } else {
            // Only the servers the account may add expressions to, as the
            // original lists them.
            let cells: Vec<Value> = servers
                .iter()
                .take(MOST_SERVERS)
                .enumerate()
                .filter(|(_, (id, _))| self.may_add.get(id).copied().unwrap_or(true))
                .map(|(index, (id, name))| {
                    let mut cell = match self.icons.get(id) {
                        Some(icon) => json!({ "kind": "tile", "id": format!("srv.{index}"), "text": ui::clip(name, 64), "src": icon, "round": true, "width": 80 }),
                        None => ui::button(&format!("srv.{index}"), &acronym(name)),
                    };
                    cell["enabled"] = json!(ready && !job.busy);
                    ui::tip(cell, name)
                })
                .collect();
            if cells.is_empty() {
                rows.push(ui::row([ui::muted("None of your servers lets you add emoji or stickers.")]));
            } else {
                rows.push(ui::row([ui::grid(4, cells)]));
            }
        }
        let mut buttons = Vec::new();
        if self.host.boolean("links") && !job.link.is_empty() && job.link.starts_with("https://") {
            buttons.push(ui::small(ui::secondary("copy", "Copy link")));
            buttons.push(ui::small(ui::secondary("open", "Open link")));
        }
        buttons.push(ui::small(ui::secondary("save", "Save file")));
        rows.push(ui::end_buttons(buttons));
        ui::dialog(ui::tree(rows));
    }

    fn save(&mut self) {
        let Some(bytes) = &self.job.bytes else {
            self.job.save_wanted = true;
            return;
        };
        if self.saving {
            return;
        }
        let name = format!("{}.{}", self.job.name, self.job.ext);
        let payload = json!({ "name": name, "bytes_base64": base64::encode(bytes) });
        self.saving = true;
        self.ask(method::FILES_SAVE, payload, "saved");
    }

    fn clone_to(&mut self, index: usize) {
        let servers = self.ordered_servers();
        let Some((server, server_name)) = servers.into_iter().take(MOST_SERVERS).nth(index) else { return };
        let Some(bytes) = self.job.bytes.clone() else { return };
        let kind = self.job.kind;
        self.job.name = if kind == Some(Kind::Emoji) { emoji_name(&self.job.name) } else { sticker_name(&self.job.name) };
        self.job.busy = true;
        self.job.status = format!("Cloning to {server_name}");
        self.job.target = server_name;
        self.host.put("last", &server);
        self.draw();
        let target = kit::text::server_id(&server).to_owned();
        let image = base64::encode(&bytes);
        if kind == Some(Kind::Emoji) {
            self.ask(method::DISCORD_ADD_EMOJI, json!({ "server": target, "name": self.job.name, "image_base64": image }), "added");
        } else {
            let tags = if self.job.tags.trim().is_empty() { self.host.string("sticker_tags") } else { self.job.tags.clone() };
            let tags = if tags.trim().is_empty() { "👻".to_owned() } else { tags };
            self.ask(method::DISCORD_ADD_STICKER, json!({ "server": target, "name": self.job.name, "tags": tags, "description": self.job.description, "image_base64": image }), "added");
        }
    }

    fn copy(&self, link: &str) {
        if link.is_empty() {
            return;
        }
        kit::post(method::CLIPBOARD_WRITE, json!({ "text": link }));
        self.toast("Link copied!");
    }

    /// The open conversation: the last one selected (a plugin that starts with one
    /// open hears of it first, with `start: true`).
    fn open_room(&mut self) -> String {
        self.room.clone()
    }

    fn menu(&mut self, action: &str, target: &str) {
        match action {
            "emoji" | "emoji-copy" => {
                let Some((id, name, animated)) = custom_emoji(target) else {
                    ui::toast("That's a Unicode emoji: only a server's custom emoji can be cloned or saved");
                    return;
                };
                if action == "emoji-copy" {
                    return self.copy(&emoji_link(&id, animated));
                }
                self.start(Job {
                    kind: Some(Kind::Emoji),
                    title: format!("Clone :{name}:"),
                    tries: vec![emoji_file(&id, animated)],
                    link: emoji_link(&id, animated),
                    name: emoji_name(&name),
                    ..Job::default()
                });
            }
            "sticker" | "sticker-copy" | "sticker-open" => {
                let id = discord_id(target).unwrap_or(target).to_owned();
                if action == "sticker-copy" {
                    return self.copy(&sticker_link(&id));
                }
                if action == "sticker-open" {
                    kit::post(method::OPEN_URL, json!({ "url": sticker_link(&id) }));
                    return;
                }
                let known = self.names.get(&id).cloned();
                let name = known.clone().unwrap_or_else(|| "sticker".to_owned());
                self.start(Job {
                    kind: Some(Kind::Sticker),
                    // A sticker whose name was never seen is "the sticker", not "the sticker sticker".
                    title: known.map_or_else(|| "Clone the sticker".to_owned(), |name| format!("Clone the sticker {name}")),
                    // An APNG or PNG answers as .png, a GIF sticker as .gif;
                    // Discord's resizing is the last try for one too big.
                    tries: vec![sticker_file(&id, "png"), sticker_file(&id, "gif"), format!("{}?size=320", sticker_file(&id, "png"))],
                    link: sticker_link(&id),
                    name: sticker_name(&name),
                    ..Job::default()
                });
            }
            "image-emoji" | "image-sticker" => {
                let Some((message, index)) = target.rsplit_once(':') else { return };
                let kind = if action == "image-emoji" { Kind::Emoji } else { Kind::Sticker };
                self.start(Job {
                    kind: Some(kind),
                    title: if kind == Kind::Emoji { "Upload this picture as an emoji".to_owned() } else { "Upload this picture as a sticker".to_owned() },
                    // The index rides in `link` until the message answers.
                    link: index.to_owned(),
                    ..Job::default()
                });
                let room = self.open_room();
                self.ask(method::MESSAGES_GET, json!({ "room": room, "message": message }), "message");
            }
            _ => {}
        }
    }

    fn dialog_input(&mut self, id: &str, value: &str) {
        match id {
            "name" => self.job.name = value.to_owned(),
            "tags" => self.job.tags = value.to_owned(),
            "description" => self.job.description = value.to_owned(),
            "save" => {
                self.asked_at = kit::now_ms();
                if self.job.bytes.is_none() {
                    self.job.save_wanted = true;
                    self.job.status = "Saving once the picture is read".to_owned();
                    self.draw();
                } else {
                    self.save();
                }
            }
            "copy" => {
                let link = self.job.link.clone();
                self.copy(&link);
            }
            "open" => kit::post(method::OPEN_URL, json!({ "url": self.job.link })),
            _ => {
                if let Some(index) = id.strip_prefix("srv.").and_then(|n| n.parse::<usize>().ok()) {
                    self.clone_to(index);
                }
            }
        }
    }
}

impl Plugin for Manager {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.ask(method::SERVERS_LIST, json!({}), "servers");
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        for (tag, answer) in self.host.absorb(ctx).replies {
            self.reply(&tag, answer);
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        match &event {
            Event::RoomSelected(_) => self.room = event.room().unwrap_or_default().to_owned(),
            Event::MessageCreate(envelope) => {
                for sticker in envelope.payload["stickers"].as_array().into_iter().flatten() {
                    if let (Some(id), Some(name)) = (sticker["id"].as_str(), sticker["name"].as_str()) {
                        if self.names.len() > 2000 {
                            self.names.clear();
                        }
                        self.names.insert(id.to_owned(), name.to_owned());
                    }
                }
                if self.room.is_empty()
                    && let Some(room) = event.room()
                    && room_parts(room).is_some()
                {
                    self.room = room.to_owned();
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn input(&mut self, ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } => {
                // An emoji's menu input carries the emoji, with whether it moves.
                let target = match ctx.emoji() {
                    Some(emoji) if action.starts_with("emoji") => emoji.markup(),
                    _ => target,
                };
                self.menu(&action, &target)
            }
            Input::Widget { slot, id, value, .. } if slot == "dialog" => self.dialog_input(&id, &value),
            Input::Dismissed { slot } if slot == "dialog" => self.shown = false,
            _ => {}
        }
    }
}

yapfast_plugin!(Manager);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_may_add_and_the_icons() {
        assert_eq!(may_add_expressions("8796093022208"), Some(true));
        assert_eq!(may_add_expressions("1073741824"), Some(true));
        assert_eq!(may_add_expressions("8"), Some(true));
        assert_eq!(may_add_expressions("1024"), Some(false));
        assert_eq!(may_add_expressions(""), None);
        assert_eq!(icon_address("https://cdn.discordapp.com/icons/1/a.png?size=128").as_deref(), Some("https://cdn.discordapp.com/icons/1/a.png?size=64"));
        assert_eq!(icon_address("https://example.com/a.png"), None);
    }

    #[test]
    fn keys_and_addresses() {
        assert_eq!(custom_emoji("<:kekw:123>"), Some(("123".into(), "kekw".into(), false)));
        assert_eq!(custom_emoji("<a:party:9>"), Some(("9".into(), "party".into(), true)));
        assert_eq!(custom_emoji("kekw:123"), Some(("123".into(), "kekw".into(), false)));
        assert_eq!(custom_emoji("👍"), None);
        assert_eq!(custom_emoji("<:x:abc>"), None);
        assert_eq!(custom_emoji(":kekw:"), None);
        assert_eq!(emoji_file("9", true), "https://cdn.discordapp.com/emojis/9.gif");
        assert_eq!(sticker_link("5"), "https://media.discordapp.net/stickers/5.png?size=512&lossless=true");
    }

    #[test]
    fn files_and_names() {
        assert_eq!(sniff(b"\x89PNG\r\n\x1a\nrest"), Some("png"));
        assert_eq!(sniff(b"GIF89a"), Some("gif"));
        assert_eq!(sniff(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("jpg"));
        assert_eq!(sniff(b"  {\"v\":\"5.5\"}"), Some("json"));
        assert_eq!(sniff(b"RIFF\0\0\0\0WEBPVP8 "), Some("webp"));
        assert_eq!(sniff(b"hello"), None);
        assert_eq!(emoji_name("party blob!"), "party_blob_");
        assert_eq!(emoji_name("a"), "a_");
        assert_eq!(emoji_name(&"x".repeat(40)).len(), 32);
        assert_eq!(sticker_name(" w "), "w_");
        assert_eq!(stem("https://cdn.discordapp.com/attachments/1/2/cat.png?ex=1"), "cat");
        assert_eq!(stem("dog.final.gif"), "dog.final");
    }
}
