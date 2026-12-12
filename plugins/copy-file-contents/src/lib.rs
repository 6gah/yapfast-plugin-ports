//! Copy File Contents: copies a text file attachment's contents to the
//! clipboard.
//!
//! Re-implemented from the behaviour of Vencord's CopyFileContents (GPL-3.0);
//! no code of it is used. Vencord puts a button on a text file's preview;
//! Yapfast gives plugins no menu or button on a file card, so the row is on
//! the message's menu, for a message with a file, and lists its text files
//! when it has more than one. The file is read with `media.get`, from what
//! Yapfast holds or fetched through its own session from Discord's CDN.

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{self, Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::base64;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// The most one `media.get` answer carries: a frame's worth of base64.
pub const MOST_READ: u64 = ((1 << 20) - 4096) / 4 * 3;
/// The most text one `clipboard.write` carries: a call is at most 1 MiB less
/// 16 KiB, its JSON included.
pub const MOST_COPIED: usize = (1 << 20) - 16 * 1024 - 256;

/// Extensions Discord previews as text, and others that are text too.
const TEXT: &[&str] = &[
    "txt", "md", "markdown", "log", "json", "json5", "jsonc", "ndjson", "csv", "tsv", "xml", "html", "htm", "xhtml", "css", "scss", "sass",
    "less", "js", "mjs", "cjs", "ts", "mts", "cts", "jsx", "tsx", "py", "pyw", "rs", "c", "h", "cc", "cpp", "cxx", "hpp", "hh", "cs", "java",
    "kt", "kts", "go", "rb", "php", "sh", "bash", "zsh", "fish", "ps1", "psm1", "bat", "cmd", "ini", "cfg", "conf", "toml", "yaml", "yml",
    "lua", "luau", "sql", "srt", "vtt", "ass", "diff", "patch", "gradle", "properties", "env", "gitignore", "gitattributes", "editorconfig",
    "svg", "tex", "bib", "r", "swift", "dart", "scala", "pl", "pm", "hs", "ex", "exs", "erl", "el", "clj", "vim", "nix", "zig", "asm", "s",
    "m", "mm", "vue", "svelte", "astro", "gd", "cmake", "mk", "makefile", "dockerfile", "csproj", "sln", "vcxproj", "plist", "rst", "adoc",
    "org", "nfo", "lst", "graphql", "gql", "proto", "tf", "hcl", "glsl", "hlsl", "wgsl", "frag", "vert", "shader", "sv", "v", "vhd", "jl",
    "nim", "cr", "d", "f90", "pas", "lisp", "scm", "rkt", "ml", "mli", "fs", "fsx", "vb", "groovy", "coffee", "elm", "purs", "sol", "mdx",
    "rtf", "tsv", "pem", "crt", "pub", "asc", "sub", "lrc", "cue", "m3u", "m3u8", "reg", "inf", "url", "desktop", "service", "lock",
];

/// One file of the message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    pub name: String,
    pub bytes: u64,
    pub media: String,
}

/// Whether a file reads as text by its name or type, or one of `more`.
pub fn is_text(name: &str, kind: Option<&str>, more: &[String]) -> bool {
    let lower = name.to_ascii_lowercase();
    let extension = lower.rsplit_once('.').map_or(lower.as_str(), |(_, extension)| extension);
    if TEXT.contains(&extension) || more.iter().any(|one| one == extension) {
        return true;
    }
    kind.is_some_and(|kind| {
        kind.starts_with("text/") || kind.contains("json") || kind.contains("xml") || kind.contains("javascript") || kind.contains("yaml")
    })
}

/// The extensions a setting lists, without dots or spaces, lowercase.
pub fn extensions(list: &str) -> Vec<String> {
    list.split([',', ' ', ';', '\n'])
        .map(|one| one.trim().trim_start_matches('.').to_ascii_lowercase())
        .filter(|one| !one.is_empty())
        .collect()
}

/// How a file's bytes become text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Binary {
    Refuse,
    Lossy,
    Base64,
}

/// A file's bytes as text: UTF-8 (a byte order mark dropped), UTF-16 with its
/// byte order mark, or what `binary` says for anything else.
pub fn decoded(bytes: &[u8], binary: Binary) -> Result<String, String> {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return decoded(rest, binary);
    }
    let utf16 = |rest: &[u8], big: bool| {
        let units: Vec<u16> = rest
            .chunks_exact(2)
            .map(|pair| if big { u16::from_be_bytes([pair[0], pair[1]]) } else { u16::from_le_bytes([pair[0], pair[1]]) })
            .collect();
        String::from_utf16(&units).map_err(|_| "it says it's UTF-16 but isn't".to_owned())
    };
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return utf16(rest, false);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return utf16(rest, true);
    }
    match std::str::from_utf8(bytes) {
        Ok(text) if !text.contains('\0') => Ok(text.to_owned()),
        _ => match binary {
            Binary::Refuse => Err("it isn't text".to_owned()),
            Binary::Lossy => Ok(String::from_utf8_lossy(bytes).replace('\0', "")),
            Binary::Base64 => Ok(base64::encode(bytes)),
        },
    }
}

/// 1.4 MB style sizes.
pub fn sized(bytes: u64) -> String {
    match bytes {
        0..=1023 => format!("{bytes} B"),
        1024..=1_048_575 => format!("{:.1} KB", bytes as f64 / 1024.0),
        _ => format!("{:.1} MB", bytes as f64 / 1_048_576.0),
    }
}

/// How many bytes `text` takes as a `clipboard.write` payload's JSON.
fn payload_size(text: &str) -> usize {
    json::to_string(&json!({ "text": text })).map_or(usize::MAX, |out| out.len())
}

/// The longest start of `text` that fits a `clipboard.write`, cut at a line
/// end where one is near.
pub fn fitting(text: &str) -> &str {
    if payload_size(text) <= MOST_COPIED {
        return text;
    }
    let (mut low, mut high) = (0, text.len());
    while low < high {
        let mid = (low + high).div_ceil(2);
        let mut cut = mid;
        while !text.is_char_boundary(cut) {
            cut -= 1;
        }
        if payload_size(&text[..cut]) <= MOST_COPIED {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    let mut cut = low;
    while !text.is_char_boundary(cut) {
        cut -= 1;
    }
    let start = &text[..cut];
    match start.rfind('\n') {
        Some(line) if line > cut / 2 => &text[..line + 1],
        _ => start,
    }
}

#[derive(Default)]
struct CopyFile {
    host: Host,
    room: String,
    /// The text files of the message the menu was about.
    files: Vec<File>,
    /// What was read and is waiting to be copied (a dialog's Copy).
    ready: Option<(String, String)>,
}

impl CopyFile {
    /// The page: the manifest's settings in groups.
    fn page(&self) {
        let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
        let mut rows = ui::group("Which files", [form(&["extensions", "any_file", "binary"])]);
        rows.extend(ui::group("Copying", [form(&["preview", "unix_lines", "toast"])]));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn binary(&self) -> Binary {
        match self.host.string("binary").as_str() {
            "lossy" => Binary::Lossy,
            "base64" => Binary::Base64,
            _ => Binary::Refuse,
        }
    }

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

    fn listed(&mut self, message: &Value) {
        let more = extensions(&self.host.string("extensions"));
        let every = self.host.boolean("any_file");
        self.files = message["attachments"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|file| every || is_text(file["name"].as_str().unwrap_or_default(), file["content_type"].as_str(), &more))
            .filter_map(|file| {
                Some(File { name: file["name"].as_str()?.to_owned(), bytes: file["bytes"].as_u64().unwrap_or(0), media: file["media"].as_str()?.to_owned() })
            })
            .filter(|file| !file.media.is_empty())
            .collect();
        match self.files.len() {
            0 if every => ui::toast("That message has no file"),
            0 => ui::toast("That message has no text file; turn on Offer every file for others"),
            1 => self.read(0),
            _ => {
                let mut rows = vec![ui::row([ui::title("Copy which file?")])];
                for (index, file) in self.files.iter().enumerate() {
                    rows.push(ui::row([ui::list_row("", &ui::clip(&file.name, 120), &sized(file.bytes), false, [ui::ghost(&format!("file.{index}"), "Copy")])]));
                }
                ui::dialog(ui::tree(rows));
            }
        }
    }

    fn read(&mut self, index: usize) {
        let Some(file) = self.files.get(index).cloned() else { return };
        if file.bytes > MOST_READ {
            ui::dialog(ui::tree([
                ui::row([ui::title(&ui::clip(&file.name, 120))]),
                ui::row([ui::text(&format!(
                    "This file is {}, and Yapfast hands a plugin at most {} of a file in one answer, so it can't be copied from here. Open it from the message instead.",
                    sized(file.bytes),
                    sized(MOST_READ)
                ))]),
            ]));
            return;
        }
        let tag = format!("file:{index}");
        if let Some(answer) = self.host.ask(method::MEDIA_GET, json!({ "url": file.media }), &tag) {
            self.reply(&tag, answer);
        }
    }

    fn got(&mut self, index: usize, answer: HostReturn) {
        let name = self.files.get(index).map(|file| file.name.clone()).unwrap_or_default();
        let bytes = match answer {
            HostReturn::Ok(value) => value["bytes_base64"].as_str().and_then(base64::decode),
            HostReturn::Denied { reason } | HostReturn::Error { message: reason } => {
                ui::toast(&format!("Couldn't read {name}: {reason}"));
                return;
            }
            _ => None,
        };
        let Some(bytes) = bytes else {
            ui::toast(&format!("Couldn't read {name}"));
            return;
        };
        let mut text = match decoded(&bytes, self.binary()) {
            Ok(text) => text,
            Err(why) => {
                ui::toast(&format!("Couldn't copy {name}: {why}; the plugin's settings can copy such files too"));
                return;
            }
        };
        if self.host.boolean("unix_lines") {
            text = text.replace("\r\n", "\n");
        }
        if self.host.boolean("preview") {
            self.show(&name, text, false);
            return;
        }
        self.copy(&name, text);
    }

    /// Copies, or, when the copy is refused (the click was too long ago) or
    /// too big, shows the file with a button that copies.
    fn copy(&mut self, name: &str, text: String) {
        let part = fitting(&text);
        if part.len() < text.len() {
            self.show(name, text, true);
            return;
        }
        match self.host.ask(method::CLIPBOARD_WRITE, json!({ "text": text }), "copy") {
            Some(HostReturn::Denied { .. }) => self.show(name, text, false),
            Some(HostReturn::Error { message }) => ui::toast(&format!("Couldn't copy {name}: {message}")),
            _ => {
                if self.host.boolean("toast") {
                    ui::toast("Copied to clipboard!");
                }
            }
        }
    }

    /// Discord's text file preview, with Vencord's button: the contents in a
    /// code block under the file's name, and under it the size with the copy icon
    /// at the end (tooltip Copy File Contents).
    fn show(&mut self, name: &str, text: String, too_big: bool) {
        // Native dialogs open on a heading: the file's name; the footer keeps its size.
        let mut rows = vec![ui::row([ui::title(&ui::clip(name, 120))]), ui::row([ui::code(&ui::clip(&text, 3000))])];
        let mut footer = vec![ui::muted(&sized(text.len() as u64))];
        if too_big {
            let part = fitting(&text).len();
            rows.push(ui::row([ui::muted(&format!(
                "File too large to copy whole: the first {} of {} fit in one copy from a plugin.",
                sized(part as u64),
                sized(text.len() as u64)
            ))]));
            footer.push(ui::at_end(ui::icon_button("copy.ready", "copy", "Copy the first part")));
        } else {
            footer.push(ui::at_end(ui::icon_button("copy.ready", "copy", "Copy File Contents")));
        }
        rows.push(ui::row(footer));
        self.ready = Some((name.to_owned(), text));
        ui::dialog(ui::tree(rows));
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        if tag == "message" {
            match answer {
                HostReturn::Ok(message) => self.listed(&message),
                HostReturn::Error { message } | HostReturn::Denied { reason: message } => ui::toast(&format!("Couldn't read that message: {message}")),
                _ => {}
            }
        } else if let Some(index) = tag.strip_prefix("file:").and_then(|n| n.parse().ok()) {
            self.got(index, answer);
        } else if tag == "copy"
            && let HostReturn::Denied { reason } | HostReturn::Error { message: reason } = answer
        {
            ui::toast(&format!("Couldn't copy: {reason}"));
        }
    }
}

impl Plugin for CopyFile {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.page();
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
            Input::Widget { slot, id, .. } if slot == "settings.page" => {
                if id == "#opened" {
                    self.page();
                }
            }
            Input::Menu { action, target } if action == "copy" => self.start(&target),
            Input::Widget { slot, id, .. } if slot == "dialog" => {
                if id == "copy.ready" {
                    if let Some((name, text)) = self.ready.take() {
                        let part = fitting(&text).to_owned();
                        self.copy(&name, part);
                    }
                } else if let Some(index) = id.strip_prefix("file.").and_then(|n| n.parse().ok()) {
                    self.read(index);
                }
            }
            _ => {}
        }
    }
}

yapfast_plugin!(CopyFile);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_files() {
        assert!(is_text("notes.TXT", None, &[]));
        assert!(is_text("main.rs", None, &[]));
        assert!(is_text("data", Some("application/json"), &[]));
        assert!(!is_text("cat.png", Some("image/png"), &[]));
        assert!(is_text("thing.foo", None, &extensions(".foo, bar")));
        assert_eq!(extensions(" .A,b ;c"), vec!["a", "b", "c"]);
    }

    #[test]
    fn decoding() {
        assert_eq!(decoded(b"\xEF\xBB\xBFhi", Binary::Refuse).unwrap(), "hi");
        assert_eq!(decoded(&[0xFF, 0xFE, b'h', 0, b'i', 0], Binary::Refuse).unwrap(), "hi");
        assert!(decoded(&[0, 159, 146, 150], Binary::Refuse).is_err());
        assert_eq!(decoded(&[b'a', 0xFF, b'b'], Binary::Lossy).unwrap(), "a\u{FFFD}b");
        assert_eq!(decoded(&[0, 1, 2], Binary::Base64).unwrap(), "AAEC");
    }

    #[test]
    fn what_fits_a_copy() {
        let small = "line\n".repeat(10);
        assert_eq!(fitting(&small), small);
        let big = "a line of text\n".repeat(80_000);
        let part = fitting(&big);
        assert!(part.len() < big.len() && part.ends_with('\n'));
        assert!(payload_size(part) <= MOST_COPIED);
        assert_eq!(sized(1536), "1.5 KB");
    }
}
