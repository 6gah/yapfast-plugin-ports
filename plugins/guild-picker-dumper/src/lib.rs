//! Guild Picker Dumper: a server's emoji and stickers, downloaded.
//!
//! Re-implemented from the behaviour of Equicord's GuildPickerDumper
//! (GPL-3.0); no code of it is used. The server's emoji and stickers come from
//! `servers.details`, each file is read through Yapfast (`media.get`), and
//! they are packed into stored zip files no larger than one save carries
//! (768 KB), or handed over one file each. Each save is the person's click in
//! the plugin's dialog, as Yapfast opens a save dialog only behind one; the
//! plugin reads ahead at most two files' worth while it waits.

pub mod zip;

use std::collections::{HashSet, VecDeque};

use kit::text::discord_id;
use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{self, Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::base64;
use zip::Zip;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// Files read in one call before the rest waits for a timer, so no call runs
/// past its deadline.
const PER_CALL: usize = 6;
/// Saves waiting for the person's click before reading pauses.
const AHEAD: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Emoji,
    Sticker,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub kind: Kind,
    pub id: String,
    pub name: String,
    /// Addresses to read, the first that answers wins.
    pub tries: Vec<String>,
    pub animated: bool,
    /// A sticker's format: 1 PNG, 2 APNG, 3 Lottie, 4 GIF.
    pub format: u64,
}

/// Characters a file name can't hold on some system, made `_`.
pub fn clean(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control() { '_' } else { c })
        .collect();
    let cleaned = cleaned.trim().trim_start_matches('.').to_owned();
    if cleaned.is_empty() { "unnamed".to_owned() } else { cleaned }
}

/// The items a `servers.details` answer lists, as the settings pick them.
pub fn items(details: &Value, emojis: bool, stickers: bool, size: &str, lottie: bool, unavailable: bool) -> Vec<Item> {
    let mut out = Vec::new();
    if emojis {
        for emoji in details["emojis"].as_array().into_iter().flatten() {
            let Some(id) = emoji["id"].as_str() else { continue };
            if !unavailable && emoji["available"] == false {
                continue;
            }
            let animated = emoji["animated"].as_bool().unwrap_or(false);
            let base = yapfast_pdk::discord::emoji_url(id, animated);
            let url = if size == "original" { base } else { format!("{base}?size={size}&quality=lossless") };
            out.push(Item { kind: Kind::Emoji, id: id.to_owned(), name: emoji["name"].as_str().unwrap_or("emoji").to_owned(), tries: vec![url], animated, format: 0 });
        }
    }
    if stickers {
        for sticker in details["stickers"].as_array().into_iter().flatten() {
            let Some(id) = sticker["id"].as_str() else { continue };
            let format = sticker["format"].as_u64().unwrap_or(1);
            let file = |ext: &str| format!("https://media.discordapp.net/stickers/{id}.{ext}");
            let tries = match format {
                3 if !lottie => continue,
                3 => vec![file("json")],
                4 => vec![file("gif")],
                // An APNG answers as .png; a few only as .gif.
                2 => vec![file("png"), file("gif")],
                _ => vec![file("png")],
            };
            out.push(Item { kind: Kind::Sticker, id: id.to_owned(), name: sticker["name"].as_str().unwrap_or("sticker").to_owned(), tries, animated: format == 2 || format == 4, format });
        }
    }
    out
}

/// What a file is from its first bytes.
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

/// The extension an item's file is saved with.
pub fn extension(item: &Item, sniffed: &str, apng: &str) -> String {
    if item.kind == Kind::Sticker && item.format == 2 && sniffed == "png" {
        return apng.to_owned();
    }
    sniffed.to_owned()
}

/// A file's name as the setting says, without its folder.
pub fn file_name(item: &Item, ext: &str, naming: &str) -> String {
    let name = clean(&item.name);
    match naming {
        "name" => format!("{name}.{ext}"),
        "id" => format!("{}.{ext}", item.id),
        _ => format!("{name}_{}.{ext}", item.id),
    }
}

/// `name` made unique among `used`: `a.png`, then `a_2.png`.
pub fn unique(name: &str, used: &mut HashSet<String>) -> String {
    if used.insert(name.to_owned()) {
        return name.to_owned();
    }
    let (stem, ext) = name.rsplit_once('.').unwrap_or((name, ""));
    for n in 2.. {
        let candidate = if ext.is_empty() { format!("{stem}_{n}") } else { format!("{stem}_{n}.{ext}") };
        if used.insert(candidate.clone()) {
            return candidate;
        }
    }
    unreachable!()
}

#[derive(Clone, Debug)]
struct Out {
    name: String,
    bytes: Vec<u8>,
}

#[derive(Default)]
struct Dumper {
    host: Host,
    servers: Vec<(String, String)>,
    // The download under way.
    server: String,
    what: String,
    items: Vec<Item>,
    next: usize,
    /// A read is out, waiting for its answer.
    reading: bool,
    /// The address being read.
    url: String,
    zip: Option<Zip>,
    parts: usize,
    used: HashSet<String>,
    ready: VecDeque<Out>,
    saving: bool,
    saved: usize,
    failed: Vec<String>,
    listed: Vec<Value>,
    finished: bool,
    running: bool,
    shown: bool,
    status: String,
}

impl Dumper {
    fn ask(&mut self, method: &str, payload: Value, tag: &str) -> Option<HostReturn> {
        self.host.ask(method, payload, tag)
    }

    fn server_name(&self) -> String {
        self.servers.iter().find(|(id, _)| *id == self.server).map(|(_, name)| name.clone()).unwrap_or_else(|| format!("server-{}", self.server))
    }

    fn start(&mut self, server: &str, action: &str) {
        if self.running && !self.finished {
            self.shown = true;
            self.status = "A download is already under way; finish or cancel it first.".to_owned();
            self.draw();
            return;
        }
        *self = Dumper { host: std::mem::take(&mut self.host), servers: std::mem::take(&mut self.servers), ..Dumper::default() };
        self.server = discord_id(server).unwrap_or(server).to_owned();
        self.what = action.to_owned();
        self.running = true;
        self.shown = true;
        self.status = "Reading the server's emoji and stickers".to_owned();
        self.draw();
        if self.servers.is_empty()
            && let Some(answer) = self.ask(method::SERVERS_LIST, json!({}), "servers")
        {
            self.reply("servers", answer);
        }
        if let Some(answer) = self.ask(method::SERVERS_DETAILS, json!({ "server": self.server }), "details") {
            self.reply("details", answer);
        }
    }

    fn kinds_word(&self) -> &'static str {
        match self.what.as_str() {
            "emojis" => "emojis",
            "stickers" => "stickers",
            _ => "emojis-and-stickers",
        }
    }

    fn details(&mut self, value: Value) {
        let emojis = self.what != "stickers";
        let stickers = self.what != "emojis";
        self.items = items(
            &value,
            emojis,
            stickers,
            &self.host.string("emoji_size"),
            self.host.boolean("lottie"),
            self.host.boolean("unavailable"),
        );
        if self.items.is_empty() {
            self.finished = true;
            self.status = format!("This server has no {} to download.", if emojis && stickers { "emoji or stickers" } else if emojis { "emoji" } else { "stickers" });
            self.draw();
            return;
        }
        self.status = format!("Reading {} files", self.items.len());
        self.pump();
    }

    /// Reads files until one is out, the saves waiting are enough, or this
    /// call has read its share; a timer carries on.
    fn pump(&mut self) {
        let mut read = 0;
        while self.running && !self.reading && self.next < self.items.len() && self.ready.len() < AHEAD {
            if read >= PER_CALL {
                let _ = yapfast_pdk::timers::after(50, "pump");
                break;
            }
            read += 1;
            self.read_current();
        }
        if self.running && !self.reading && self.next >= self.items.len() && !self.finished {
            self.finish();
        }
        self.draw();
    }

    fn read_current(&mut self) {
        let Some(item) = self.items.get_mut(self.next) else { return };
        if item.tries.is_empty() {
            let name = item.name.clone();
            self.failed.push(name);
            self.next += 1;
            return;
        }
        let url = item.tries.remove(0);
        self.url = url.clone();
        self.reading = true;
        if let Some(answer) = self.ask(method::MEDIA_GET, json!({ "url": url }), "media") {
            self.got(answer);
        }
    }

    fn got(&mut self, answer: HostReturn) {
        self.reading = false;
        let bytes = match answer {
            HostReturn::Ok(value) => value["bytes_base64"].as_str().and_then(base64::decode),
            _ => None,
        };
        let Some(item) = self.items.get(self.next).cloned() else { return };
        let sniffed = bytes.as_deref().and_then(sniff);
        let (Some(bytes), Some(sniffed)) = (bytes, sniffed) else {
            // Not a picture (or nothing): the next address, or give it up.
            if self.items[self.next].tries.is_empty() {
                self.failed.push(item.name.clone());
                self.next += 1;
            }
            return;
        };
        self.next += 1;
        let ext = extension(&item, sniffed, &self.host.string("apng_ext"));
        let name = file_name(&item, &ext, &self.host.string("naming"));
        if self.host.boolean("list") {
            self.listed.push(json!({ "kind": if item.kind == Kind::Emoji { "emoji" } else { "sticker" }, "id": item.id, "name": item.name,
                "animated": item.animated, "file": name, "url": self.url.split('?').next().unwrap_or_default() }));
        }
        self.put(&name, item.kind, bytes);
    }

    fn part_bytes(&self) -> usize {
        (self.host.integer("part_kb").clamp(64, 740) as usize) << 10
    }

    /// One file into the current zip, or handed over by itself.
    fn put(&mut self, name: &str, kind: Kind, bytes: Vec<u8>) {
        let zipped = self.host.string("packing") != "files";
        if !zipped {
            let name = unique(name, &mut self.used);
            self.ready.push_back(Out { name, bytes });
            return;
        }
        let folder = if !self.host.boolean("folders") || self.what != "both" {
            ""
        } else if kind == Kind::Emoji {
            "emojis/"
        } else {
            "stickers/"
        };
        let name = unique(&format!("{folder}{name}"), &mut self.used);
        let most = self.part_bytes();
        if let Some(zip) = &self.zip
            && !zip.is_empty()
            && zip.size_with(&name, bytes.len()) > most
        {
            self.close_part();
        }
        self.zip.get_or_insert_with(|| Zip::new(kit::now_ms())).add(&name, &bytes);
    }

    fn close_part(&mut self) {
        let Some(zip) = self.zip.take() else { return };
        if zip.is_empty() {
            return;
        }
        self.parts += 1;
        let base = format!("{}-{}", clean(&self.server_name()), self.kinds_word());
        let name = if self.parts == 1 { format!("{base}.zip") } else { format!("{base}-{}.zip", self.parts) };
        self.ready.push_back(Out { name, bytes: zip.finish() });
    }

    fn finish(&mut self) {
        self.finished = true;
        if !self.listed.is_empty() {
            let list = json::to_string_pretty(&json!({ "server": self.server, "name": self.server_name(), "items": self.listed })).unwrap_or_default();
            let name = format!("{}-{}-list.json", clean(&self.server_name()), self.kinds_word());
            self.put(&name, Kind::Emoji, list.into_bytes());
        }
        self.close_part();
        // The bar says how many were read and the card under it what is left
        // to save; the ones that couldn't be read are named in their own line.
        self.status.clear();
    }

    fn save(&mut self) {
        if self.saving {
            return;
        }
        let Some(out) = self.ready.front() else { return };
        // One call is one frame: past about 740 KB once encoded it can't go.
        if out.bytes.len() > 740 << 10 {
            self.status = format!("{} is {} KB, more than one save carries; it is skipped.", out.name, out.bytes.len().div_ceil(1024));
            self.ready.pop_front();
            return self.pump();
        }
        self.saving = true;
        let payload = json!({ "name": out.name, "bytes_base64": base64::encode(&out.bytes) });
        if let Some(answer) = self.ask(method::FILES_SAVE, payload, "saved") {
            self.reply("saved", answer);
        }
        self.draw();
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        match tag {
            "servers" => match answer {
                HostReturn::Ok(value) => {
                    self.servers = value
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|server| Some((discord_id(server["id"].as_str()?).unwrap_or_default().to_owned(), server["name"].as_str()?.to_owned())))
                        .collect();
                }
                HostReturn::Unsupported => {}
                _ => {}
            },
            "details" => match answer {
                HostReturn::Ok(value) => self.details(value),
                HostReturn::Denied { reason } | HostReturn::Error { message: reason } => {
                    self.finished = true;
                    self.running = false;
                    self.status = format!("Yapfast couldn't read that server: {reason}");
                    self.draw();
                }
                _ => {}
            },
            "media" => {
                self.got(answer);
                self.pump();
            }
            "saved" => {
                self.saving = false;
                match answer {
                    HostReturn::Ok(value) if value["saved"] == true => {
                        self.ready.pop_front();
                        self.saved += 1;
                        ui::toast(&format!("Saved {}", value["name"].as_str().unwrap_or("the file")));
                    }
                    HostReturn::Ok(_) => self.status = "Not saved; Save tries it again, Skip leaves it out.".to_owned(),
                    HostReturn::Denied { reason } | HostReturn::Error { message: reason } => self.status = format!("Couldn't save: {reason}"),
                    _ => {}
                }
                self.pump();
            }
            _ => {}
        }
    }

    fn draw(&self) {
        if !self.shown {
            return;
        }
        let title = format!("Download {}'s {}", self.server_name(), self.kinds_word().replace('-', " "));
        let mut rows = vec![ui::row([ui::title(&title)])];
        let total = self.items.len().max(1);
        if !self.items.is_empty() {
            let mut bar = ui::progress(&format!("{} of {} read", self.next.min(self.items.len()), self.items.len()), self.next.min(total) as f64, 0.0, total as f64, "accent");
            bar["fill"] = json!(true);
            rows.push(ui::row([bar]));
        }
        if !self.status.is_empty() {
            rows.push(ui::row([ui::muted(&self.status)]));
        }
        let mut buttons = Vec::new();
        if self.running && !self.finished {
            buttons.push(ui::secondary("cancel", "Cancel"));
        }
        if let Some(out) = self.ready.front() {
            // The part waiting for its click, as one card, its Save the
            // dialog's main action.
            let size = out.bytes.len().div_ceil(1024);
            let waiting = self.ready.len() - 1;
            let more = if waiting == 0 { String::new() } else { format!(" \u{b7} {waiting} more waiting") };
            rows.push(ui::card([ui::heading(&out.name), ui::muted(&format!("{size} KB{more}"))]));
            buttons.push(ui::ghost("skip", "Skip it"));
            buttons.push(ui::enabled(ui::primary("save", &format!("Save {}", ui::clip(&out.name, 48))), !self.saving));
        } else if self.finished && self.running {
            rows.push(ui::row([ui::text(&format!("Done: {} file{} saved.", self.saved, if self.saved == 1 { "" } else { "s" }))]));
        } else if self.running {
            rows.push(ui::row([ui::spinner("Reading")]));
        }
        if !self.failed.is_empty() {
            let shown: Vec<String> = self.failed.iter().take(12).cloned().collect();
            rows.push(ui::row([ui::muted(&format!("Couldn't read: {}{}", shown.join(", "), if self.failed.len() > 12 { ", …" } else { "" }))]));
        }
        // Said once, before the first save: after that the parts speak for themselves.
        if self.ready.len() > 1 && self.saved == 0 {
            rows.push(ui::row([ui::muted("Yapfast saves 768 KB at most per file, one click each, so a big server comes in parts.")]));
        }
        if !buttons.is_empty() {
            rows.push(ui::end_buttons(buttons));
        }
        ui::dialog(ui::tree(rows));
    }
}

/// The plugin's page: its settings in sections.
pub const SECTIONS: &[(&str, &[&str])] = &[
    ("Files", &["packing", "naming", "list"]),
    ("Zip files", &["folders", "part_kb"]),
    ("Emoji", &["emoji_size", "unavailable"]),
    ("Stickers", &["apng_ext", "lottie"]),
];

fn draw_page() {
    kit::form::show(None, SECTIONS);
}

impl Plugin for Dumper {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        for (tag, answer) in self.host.absorb(ctx).replies {
            self.reply(&tag, answer);
        }
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag == "pump" {
            self.pump();
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } => self.start(&target, &action),
            Input::Widget { slot, id, .. } if slot == "dialog" => match id.as_str() {
                "save" => self.save(),
                "skip" => {
                    self.ready.pop_front();
                    self.pump();
                }
                "cancel" => {
                    self.running = false;
                    self.finished = true;
                    self.ready.clear();
                    self.zip = None;
                    self.status = "Cancelled.".to_owned();
                    self.draw();
                }
                _ => {}
            },
            Input::Widget { slot, id, .. } if slot == "settings.page" && id == "#opened" => draw_page(),
            Input::Dismissed { slot } if slot == "dialog" => self.shown = false,
            _ => {}
        }
    }
}

yapfast_plugin!(Dumper);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_is_in_a_section() {
        assert!(kit::form::missing(MANIFEST, SECTIONS).is_empty());
    }

    fn details() -> Value {
        json!({ "roles": [], "emojis": [
            { "id": "1", "name": "kekw", "animated": false, "url": "", "available": true },
            { "id": "2", "name": "party:blob", "animated": true, "url": "", "available": false } ],
          "stickers": [
            { "id": "10", "name": "wave", "format": 2, "url": "" },
            { "id": "11", "name": "lottie", "format": 3, "url": "" },
            { "id": "12", "name": "gif", "format": 4, "url": "" } ] })
    }

    #[test]
    fn what_is_read() {
        let all = items(&details(), true, true, "512", true, true);
        assert_eq!(all.len(), 5);
        assert_eq!(all[0].tries, vec!["https://cdn.discordapp.com/emojis/1.png?size=512&quality=lossless"]);
        assert_eq!(all[1].tries, vec!["https://cdn.discordapp.com/emojis/2.gif?size=512&quality=lossless"]);
        assert_eq!(all[2].tries, vec!["https://media.discordapp.net/stickers/10.png", "https://media.discordapp.net/stickers/10.gif"]);
        assert_eq!(all[4].tries, vec!["https://media.discordapp.net/stickers/12.gif"]);
        assert_eq!(items(&details(), true, false, "original", false, false).len(), 1);
        assert_eq!(items(&details(), false, true, "512", false, true).len(), 2);
        assert_eq!(items(&details(), true, false, "original", true, true)[0].tries, vec!["https://cdn.discordapp.com/emojis/1.png"]);
    }

    #[test]
    fn names() {
        let all = items(&details(), true, true, "512", true, true);
        assert_eq!(file_name(&all[1], "gif", "name_id"), "party_blob_2.gif");
        assert_eq!(file_name(&all[0], "png", "name"), "kekw.png");
        assert_eq!(file_name(&all[0], "png", "id"), "1.png");
        assert_eq!(extension(&all[2], "png", "apng"), "apng");
        assert_eq!(extension(&all[2], "gif", "apng"), "gif");
        assert_eq!(extension(&all[0], "png", "apng"), "png");
        let mut used = HashSet::new();
        assert_eq!(unique("a.png", &mut used), "a.png");
        assert_eq!(unique("a.png", &mut used), "a_2.png");
        assert_eq!(clean(" ..a/b?c "), "a_b_c");
        assert_eq!(clean("///"), "___");
        assert_eq!(clean(""), "unnamed");
    }
}
