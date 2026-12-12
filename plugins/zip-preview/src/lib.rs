//! Zip Preview: the contents of a ZIP attachment, from its table of contents.
//!
//! Re-implemented from the behaviour of Equicord's ZipPreview (GPL-3.0); no
//! code of it is used. Yapfast hands a plugin an attachment's bytes only from
//! what the picture store already holds (never a fetch), and only up to what
//! one answer carries; a file that doesn't fit says so. Only the central
//! directory is read, so nothing is unpacked.

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::json;
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::base64;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const ZIPPY: &[&str] = &["zip", "jar", "apk", "cbz", "epub", "docx", "xlsx", "pptx", "odt", "ods", "odp", "mcpack", "mrpack", "xpi", "aab", "war", "ipa"];

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub name: String,
    pub packed: u64,
    pub size: u64,
    pub date: String,
    pub folder: bool,
    pub encrypted: bool,
    /// How it is packed (0 stored, 8 deflated) and where its local header is.
    pub method: u16,
    pub offset: u64,
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

/// The entries of a ZIP's central directory.
pub fn entries(bytes: &[u8]) -> Result<Vec<Entry>, String> {
    if bytes.len() < 22 {
        return Err("that isn't a ZIP file".to_owned());
    }
    // The end-of-directory record is the last place with its signature, at
    // most 64 KiB of comment from the end.
    let from = bytes.len().saturating_sub(22 + 65_535);
    let end = (from..=bytes.len() - 22).rev().find(|&i| bytes[i..i + 4] == [0x50, 0x4b, 0x05, 0x06]).ok_or("that isn't a ZIP file")?;
    let count = u16_at(bytes, end + 10).ok_or("the directory is cut short")? as usize;
    let offset = u32_at(bytes, end + 16).ok_or("the directory is cut short")? as usize;
    if offset == 0xFFFF_FFFF || count == 0xFFFF {
        return Err("this is a ZIP64 file, which this plugin can't list".to_owned());
    }
    let mut out = Vec::new();
    let mut at = offset;
    for _ in 0..count {
        if bytes.get(at..at + 4) != Some(&[0x50, 0x4b, 0x01, 0x02]) {
            return Err("the directory is damaged".to_owned());
        }
        let flags = u16_at(bytes, at + 8).ok_or("damaged")?;
        let method = u16_at(bytes, at + 10).ok_or("damaged")?;
        let local = u64::from(u32_at(bytes, at + 42).ok_or("damaged")?);
        let time = u16_at(bytes, at + 12).ok_or("damaged")?;
        let date = u16_at(bytes, at + 14).ok_or("damaged")?;
        let packed = u64::from(u32_at(bytes, at + 20).ok_or("damaged")?);
        let size = u64::from(u32_at(bytes, at + 24).ok_or("damaged")?);
        let name_length = u16_at(bytes, at + 28).ok_or("damaged")? as usize;
        let extra = u16_at(bytes, at + 30).ok_or("damaged")? as usize;
        let comment = u16_at(bytes, at + 32).ok_or("damaged")? as usize;
        let raw = bytes.get(at + 46..at + 46 + name_length).ok_or("damaged")?;
        let name = String::from_utf8_lossy(raw).into_owned();
        out.push(Entry {
            folder: name.ends_with('/'),
            name,
            packed,
            size,
            date: format!("{:04}-{:02}-{:02} {:02}:{:02}", 1980 + (date >> 9), (date >> 5) & 15, date & 31, time >> 11, (time >> 5) & 63),
            encrypted: flags & 1 == 1,
            method,
            offset: local,
        });
        at += 46 + name_length + extra + comment;
    }
    Ok(out)
}

/// The most of a file the file view reads, as text.
const MOST_SHOWN: u64 = 64 * 1024;

/// One file's contents out of the archive, as Equicord's file view reads
/// them: stored or deflated, never encrypted, and not too big to show.
pub fn contents(bytes: &[u8], entry: &Entry) -> Result<Vec<u8>, String> {
    if entry.encrypted {
        return Err("this file is encrypted".to_owned());
    }
    if entry.size > MOST_SHOWN {
        return Err("this file is too large to preview".to_owned());
    }
    let at = usize::try_from(entry.offset).map_err(|_| "damaged")?;
    if bytes.get(at..at + 4) != Some(&[0x50, 0x4b, 0x03, 0x04]) {
        return Err("the file is damaged".to_owned());
    }
    let name_length = u16_at(bytes, at + 26).ok_or("damaged")? as usize;
    let extra = u16_at(bytes, at + 28).ok_or("damaged")? as usize;
    let start = at + 30 + name_length + extra;
    let packed = bytes.get(start..start + entry.packed as usize).ok_or("the file is cut short")?;
    match entry.method {
        0 => Ok(packed.to_vec()),
        8 => miniz_oxide::inflate::decompress_to_vec_with_limit(packed, MOST_SHOWN as usize).map_err(|_| "the file is damaged".to_owned()),
        _ => Err("this file is packed in a way this plugin can't read".to_owned()),
    }
}

/// Sizes as Equicord's formatBytes writes them: `5 B`, `1.50 KB`, `2.25 MB`.
pub fn sized(bytes: u64) -> String {
    match bytes {
        0..=1023 => format!("{bytes} B"),
        1024..=1_048_575 => format!("{:.2} KB", bytes as f64 / 1024.0),
        _ => format!("{:.2} MB", bytes as f64 / 1_048_576.0),
    }
}

/// What one folder of the archive holds, as Equicord's getVisibleEntries
/// finds it: the folders under it (sorted, once each) and its own files.
pub fn visible<'a>(all: &'a [Entry], path: &str) -> (Vec<String>, Vec<&'a Entry>) {
    let prefix = if path.is_empty() { String::new() } else { format!("{path}/") };
    let mut folders: Vec<String> = Vec::new();
    let mut files = Vec::new();
    for entry in all {
        let Some(rest) = entry.name.strip_prefix(&prefix) else { continue };
        match rest.find('/') {
            None if !rest.is_empty() => files.push(entry),
            Some(slash) => {
                let folder = rest[..slash].to_owned();
                if !folders.contains(&folder) {
                    folders.push(folder);
                }
            }
            None => {}
        }
    }
    folders.sort();
    (folders, files)
}

/// `that isn't a ZIP file` as Equicord's state lines read: `That isn't a ZIP file.`
fn state_line(why: &str) -> String {
    let mut chars = why.chars();
    let first = chars.next().map(|c| c.to_uppercase().collect::<String>()).unwrap_or_default();
    format!("{first}{}.", chars.as_str().trim_end_matches('.'))
}

#[derive(Default)]
struct Zip {
    host: Host,
    room: String,
    /// Zip attachments of the message being looked at: (name, media).
    files: Vec<(String, String)>,
    /// The archive shown: its name, its entries and the folder open in it.
    shown: Option<(String, Vec<Entry>)>,
    /// The archive's bytes, for the file view.
    bytes: Vec<u8>,
    path: String,
}

impl Zip {
    /// The open conversation: the last one selected (a plugin that starts with one
    /// open hears of it first, with `start: true`).
    fn open_room(&mut self) -> String {
        self.room.clone()
    }

    fn start(&mut self, message: &str) {
        let room = self.open_room();
        if let Some(answer) = self.host.ask(method::MESSAGES_GET, json!({ "room": room, "message": message }), "message") {
            self.reply("message", answer);
        }
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        if tag == "message" {
            let HostReturn::Ok(message) = answer else { return };
            self.files = message["attachments"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|a| {
                    let name = a["name"].as_str().unwrap_or_default().to_lowercase();
                    let kind = a["content_type"].as_str().unwrap_or_default();
                    name.rsplit('.').next().is_some_and(|ext| ZIPPY.contains(&ext)) || kind == "application/zip"
                })
                .filter_map(|a| Some((a["name"].as_str()?.to_owned(), a["media"].as_str()?.to_owned())))
                .collect();
            match self.files.len() {
                0 => ui::toast("No ZIP in that message"),
                1 => self.open(0),
                _ => {
                    let mut rows = vec![ui::row([ui::title("Which ZIP?")]), ui::row([ui::muted("The message has several. Pick the one to look inside.")])];
                    for (i, (name, _)) in self.files.iter().enumerate() {
                        rows.push(ui::row([ui::list_choice(&format!("zip{i}"), "", name, "", false, false)]));
                    }
                    ui::dialog(ui::tree(rows));
                }
            }
        } else if let Some(index) = tag.strip_prefix("file:").and_then(|n| n.parse::<usize>().ok()) {
            let name = self.files.get(index).map(|(n, _)| n.clone()).unwrap_or_default();
            self.show(&name, answer);
        }
    }

    fn open(&mut self, index: usize) {
        let Some((_, media)) = self.files.get(index).cloned() else { return };
        let tag = format!("file:{index}");
        if let Some(answer) = self.host.ask(method::MEDIA_GET, json!({ "url": media }), &tag) {
            self.reply(&tag, answer);
        }
    }

    fn show(&mut self, name: &str, answer: HostReturn) {
        let bytes = match answer {
            HostReturn::Ok(value) => value["bytes_base64"].as_str().and_then(base64::decode),
            HostReturn::Denied { reason } | HostReturn::Error { message: reason } => return self.state(name, &reason),
            _ => None,
        };
        let Some(bytes) = bytes else { return self.state(name, "Failed to preview ZIP.") };
        match entries(&bytes) {
            Err(why) => self.state(name, &why),
            Ok(all) => {
                self.shown = Some((name.to_owned(), all));
                self.bytes = bytes;
                self.path.clear();
                self.draw();
            }
        }
    }

    /// A dialog with only one of Equicord's muted state lines.
    fn state(&mut self, name: &str, why: &str) {
        self.shown = None;
        ui::dialog(ui::tree([ui::row([ui::title(name)]), ui::row([ui::muted(&state_line(why))])]));
    }

    /// Equicord's inline browser in the dialog: the path as a breadcrumb of
    /// links (/ then each folder, the open one muted), the folders as links
    /// ending in /, then the files with their size.
    fn draw(&self) {
        let Some((name, all)) = &self.shown else { return };
        // Equicord's card head: the name, its size under it.
        let mut tree = vec![ui::row([ui::title(name)]), ui::row([ui::muted(&sized(self.bytes.len() as u64))])];
        let files_only: Vec<&Entry> = all.iter().filter(|e| !e.folder).collect();
        if files_only.is_empty() {
            tree.push(ui::row([ui::muted("This ZIP is empty.")]));
            return ui::dialog(ui::tree(tree));
        }
        // Equicord's path line, the open folder as `/src/`, each folder in
        // it a link back up to it.
        // At the root there is nothing to go back to: no lone "/" line.
        let mut crumbs = Vec::new();
        if !self.path.is_empty() {
            crumbs.push(ui::link("crumb.0", "/"));
            let parts: Vec<&str> = self.path.split('/').collect();
            for (index, part) in parts.iter().enumerate() {
                if index + 1 == parts.len() {
                    crumbs.push(ui::muted(&format!("{part}/")));
                } else {
                    crumbs.push(ui::link(&format!("crumb.{}", index + 1), part));
                }
            }
        }
        if !crumbs.is_empty() {
            tree.push(ui::row(crumbs));
        }
        let most = self.host.integer("rows").clamp(5, 60) as usize;
        let (folders, files) = visible(all, &self.path);
        if folders.len() + files.len() > most {
            tree.push(ui::row([ui::muted(&format!("Only showing first {most} entries."))]));
        }
        if folders.is_empty() && files.is_empty() {
            tree.push(ui::row([ui::muted("This folder is empty.")]));
        }
        for (index, folder) in folders.iter().enumerate().take(most) {
            tree.push(ui::row([ui::glyph("folder", "muted"), ui::link(&format!("dir.{index}"), &format!("{folder}/"))]));
        }
        for entry in files.iter().take(most.saturating_sub(folders.len())) {
            let leaf = entry.name.rsplit('/').next().unwrap_or(&entry.name);
            let at = all.iter().position(|each| std::ptr::eq(each, *entry)).unwrap_or_default();
            tree.push(ui::row([ui::glyph("file", "muted"), ui::link(&format!("file.{at}"), leaf), ui::muted(&format!("({})", sized(entry.size)))]));
        }
        ui::dialog(ui::tree(tree));
    }

    /// Equicord's file view: the file's name, its text as a code block, and
    /// Copy; Back returns to the folder it was in.
    fn view(&self, at: usize) {
        let Some((_, all)) = &self.shown else { return };
        let Some(entry) = all.get(at) else { return };
        let leaf = entry.name.rsplit('/').next().unwrap_or(&entry.name);
        let mut tree = vec![ui::row([ui::title(leaf)])];
        match contents(&self.bytes, entry).and_then(|data| String::from_utf8(data).map_err(|_| "this file isn't text, so it can't be previewed".to_owned())) {
            Ok(text) => {
                let shown = ui::clip(&text, 3900);
                tree.push(ui::row([ui::code(&shown)]));
                if shown.len() < text.len() {
                    tree.push(ui::row([ui::muted("Only the start of the file is shown.")]));
                }
                tree.push(ui::end_buttons([ui::secondary("back", "Back"), ui::primary(&format!("copy.{at}"), "Copy")]));
            }
            Err(why) => {
                tree.push(ui::row([ui::muted(&state_line(&why))]));
                tree.push(ui::end_buttons([ui::secondary("back", "Back")]));
            }
        }
        ui::dialog(ui::tree(tree));
    }

    fn copy(&mut self, at: usize) {
        let Some((_, all)) = &self.shown else { return };
        let Some(text) = all.get(at).and_then(|entry| contents(&self.bytes, entry).ok()).and_then(|data| String::from_utf8(data).ok()) else { return };
        let _ = self.host.ask(method::CLIPBOARD_WRITE, json!({ "text": text }), "copy");
        ui::toast("Copied to clipboard");
    }

    fn navigate(&mut self, id: &str) {
        let Some((_, all)) = &self.shown else { return };
        if let Some(index) = id.strip_prefix("dir.").and_then(|n| n.parse::<usize>().ok()) {
            let (folders, _) = visible(all, &self.path);
            let Some(folder) = folders.get(index) else { return };
            self.path = if self.path.is_empty() { folder.clone() } else { format!("{}/{folder}", self.path) };
        } else if let Some(at) = id.strip_prefix("file.").and_then(|n| n.parse::<usize>().ok()) {
            return self.view(at);
        } else if let Some(at) = id.strip_prefix("copy.").and_then(|n| n.parse::<usize>().ok()) {
            return self.copy(at);
        } else if id == "back" {
        } else if let Some(depth) = id.strip_prefix("crumb.").and_then(|n| n.parse::<usize>().ok()) {
            self.path = self.path.split('/').take(depth).collect::<Vec<_>>().join("/");
        } else {
            return;
        }
        self.draw();
    }
}

impl Plugin for Zip {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        for (tag, answer) in self.host.absorb(ctx).replies {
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
            Input::Menu { action, target } if action == "zip" => self.start(&target),
            Input::Widget { id, .. } => {
                if let Some(index) = id.strip_prefix("zip").and_then(|n| n.parse::<usize>().ok()) {
                    self.open(index);
                } else {
                    self.navigate(&id);
                }
            }
            _ => {}
        }
    }
}

yapfast_plugin!(Zip);

#[cfg(test)]
mod tests {
    use super::*;

    /// A ZIP with a folder and two stored files, made by hand.
    pub fn sample() -> Vec<u8> {
        fn local(name: &str, data: &[u8]) -> Vec<u8> {
            let mut v = vec![0x50, 0x4b, 0x03, 0x04, 20, 0, 0, 0, 0, 0, 0, 0, 0x21, 0x00];
            v.extend_from_slice(&0u32.to_le_bytes());
            v.extend_from_slice(&(data.len() as u32).to_le_bytes());
            v.extend_from_slice(&(data.len() as u32).to_le_bytes());
            v.extend_from_slice(&(name.len() as u16).to_le_bytes());
            v.extend_from_slice(&0u16.to_le_bytes());
            v.extend_from_slice(name.as_bytes());
            v.extend_from_slice(data);
            v
        }
        fn central(name: &str, size: u32, offset: u32) -> Vec<u8> {
            let mut v = vec![0x50, 0x4b, 0x01, 0x02, 20, 0, 20, 0, 0, 0, 0, 0, 0x00, 0x60, 0x21, 0x58];
            v.extend_from_slice(&0u32.to_le_bytes());
            v.extend_from_slice(&size.to_le_bytes());
            v.extend_from_slice(&size.to_le_bytes());
            v.extend_from_slice(&(name.len() as u16).to_le_bytes());
            v.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            v.extend_from_slice(&offset.to_le_bytes());
            v.extend_from_slice(name.as_bytes());
            v
        }
        let mut out = Vec::new();
        let mut directory = Vec::new();
        for (name, data) in [("docs/", &b""[..]), ("docs/readme.txt", &b"hello"[..]), ("a.bin", &[1u8, 2, 3][..])] {
            let offset = out.len() as u32;
            out.extend(local(name, data));
            directory.extend(central(name, data.len() as u32, offset));
        }
        let start = out.len() as u32;
        out.extend(&directory);
        out.extend([0x50, 0x4b, 0x05, 0x06, 0, 0, 0, 0, 3, 0, 3, 0]);
        out.extend((directory.len() as u32).to_le_bytes());
        out.extend(start.to_le_bytes());
        out.extend([0, 0]);
        out
    }

    #[test]
    fn the_directory() {
        let all = entries(&sample()).unwrap();
        assert_eq!(all.len(), 3);
        assert!(all[0].folder);
        assert_eq!((all[1].name.as_str(), all[1].size), ("docs/readme.txt", 5));
        assert_eq!(all[1].date, "2024-01-01 12:00");
        assert!(entries(b"not a zip at all, nope").is_err());
        assert_eq!(sized(1536), "1.50 KB");
        let (folders, files) = visible(&all, "");
        assert_eq!((folders, files.len()), (vec!["docs".to_owned()], 1));
        let (folders, files) = visible(&all, "docs");
        assert!(folders.is_empty() && files[0].name == "docs/readme.txt");
    }

    #[test]
    fn a_stored_file_is_read_back() {
        let bytes = sample();
        let all = entries(&bytes).unwrap();
        assert_eq!(contents(&bytes, &all[1]).unwrap(), b"hello");
        assert_eq!(contents(&bytes, &all[2]).unwrap(), [1, 2, 3]);
    }
}
