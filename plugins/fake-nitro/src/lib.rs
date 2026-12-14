//! Fake Nitro: fake emoji and sticker links shown as real emoji and stickers.
//!
//! A port of Vencord's FakeNitro (GPL-3.0-or-later; Arjix, D3SOX, Ven, fawn,
//! captain, Nuckyz, AutumnVN, sadan), with Equicord's split hyperlink
//! settings:
//! https://github.com/Vendicated/Vencord/tree/ff5810de5ac334c912321d7528d6d923d28c2db5/src/plugins/fakeNitro
//!
//! Receiving (the original's `transformAst`, `patchFakeNitroStickers` and
//! `shouldIgnoreEmbed`, same regexes and the same "compound sentence" rule):
//! a link to `/emojis/<id>.(png|webp|gif)` is shown as that custom emoji
//! (animated for `.gif` or `animated=true`), named by its `name=`; a link to
//! `/stickers/<id>.` leaves the text and its picture shows as a sticker; the
//! emoji links' pictures are hidden. Only when the message is just the link
//! (or one `[text](link)`), unless compound sentences are on.
//!
//! Sending (the original's patches and its pre-send and pre-edit listeners):
//! the plugin asks Yapfast to offer the emoji and stickers this account can't
//! use (`ui.picker_options` `locked_emoji`, `locked_stickers`), as the
//! original's patches make them pickable. A message's locked custom emoji
//! reach `message_pre_send` and `message_pre_edit` written as `<:name:id>`
//! and named in the draft's `locked_emoji`; each becomes its link
//! ([`emoji_link`], with `size`, `name` and `lossless`), as a
//! `[{{NAME}}](link)` hyperlink when asked, a space either side where a word
//! touches it. A locked sticker reaches `message_pre_send` as a draft of its
//! own; it becomes its link ([`sticker_link`]) in place of the sticker, or, for
//! an animated (APNG) one, a GIF made frame by frame ([`apng`]) offered for
//! upload. Where links show no previews (no Embed Links), the original's
//! "Hold on!" question comes first.

pub mod apng;

use kit::Host;
use kit::{Decorate, DecorateRequest, ui};
use yapfast_pdk::hook::{LockedEmoji, LockedSticker};
use yapfast_pdk::json::{json, Value};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// The original's `DEFAULT_EMOJI_SIZE` and `DEFAULT_STICKER_SIZE`.
pub const DEFAULT_EMOJI_SIZE: u32 = 48;
pub const DEFAULT_STICKER_SIZE: u32 = 160;
/// A decoration names at most this many links (the host's cap).
const MAX_LINKS: usize = 16;

/// Discord's `format_type` of an animated PNG sticker, and a GIF one.
const APNG: u64 = 2;
const GIF: u64 = 4;
/// How soon the next step of a GIF is made.
const STEP_MS: u64 = 50;
/// The largest file one `messages.send` call carries from the plugin: a call
/// is one 1 MiB frame, base64 costs a third more, and the call has fields of
/// its own. A technical limit of the pipe, not a policy.
const MOST_GIF: usize = ((1 << 20) - 16 * 1024) / 4 * 3;

#[derive(Default)]
struct FakeNitro {
    host: Host,
    /// The `ui.picker_options` last asked for, so a settings change asks again
    /// only when it changes them.
    unlocked: Option<(bool, bool)>,
    /// What the open dialog is about.
    asking: Option<Asking>,
    /// An edit the person said to save anyway: its text once changed, which
    /// the next try with the same text saves without asking.
    edit_anyway: Option<String>,
    /// An animated sticker on its way to a GIF.
    making: Option<Making>,
}

/// The question a dialog asks.
enum Asking {
    /// No Embed Links where it goes: send anyway, as written with its links.
    /// `room` and `body` are the message's; `edit` when it is an edit, and
    /// `typed` when its text came from the composer (not a sticker's own).
    Embed { room: String, body: String, edit: bool, typed: bool },
    /// An animated sticker can't go without Attach Files: OK alone.
    NoFiles,
    /// The GIF made of an animated sticker, to upload or not.
    Upload { room: String, name: String, gif: Vec<u8> },
}

/// An animated sticker on its way to a GIF: first its file, then the frames.
struct Making {
    room: String,
    sticker: LockedSticker,
    converter: Option<apng::Converter>,
}

/// How the sending side is set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Send {
    pub emoji: bool,
    pub emoji_size: u32,
    pub stickers: bool,
    pub sticker_size: u32,
    pub emoji_links: bool,
    pub sticker_links: bool,
    pub text: String,
}

impl Default for Send {
    fn default() -> Self {
        Send {
            emoji: true,
            emoji_size: DEFAULT_EMOJI_SIZE,
            stickers: true,
            sticker_size: DEFAULT_STICKER_SIZE,
            emoji_links: true,
            sticker_links: true,
            text: "{{NAME}}".to_owned(),
        }
    }
}

/// What the original's pre-send listener makes of a draft.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sending {
    /// Nothing of the bypass in it: it goes as it is.
    Unchanged,
    /// The text with its links in place of the locked emoji and sticker,
    /// which goes in the sticker's place.
    Changed { body: String, sticker_out: bool },
    /// An animated sticker: not sent as a link but as a GIF the plugin makes.
    Animated(LockedSticker),
}

/// What the receiving side is set to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Receive {
    pub emojis: bool,
    pub stickers: bool,
    pub compound: bool,
}

/// One link of a message, as Discord's markdown finds it: a bare address, or
/// a masked `[text](address)`, with the text it takes in the message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    /// The link as written: the address, or the whole `[text](address)`.
    pub written: String,
    pub target: String,
}

/// What a message becomes: words shown as others, links whose pictures are
/// hidden, links whose pictures are stickers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Transform {
    pub replace: Vec<(String, String)>,
    pub hide_links: Vec<String>,
    pub sticker_links: Vec<String>,
}

impl Transform {
    pub fn is_empty(&self) -> bool {
        self.replace.is_empty() && self.hide_links.is_empty() && self.sticker_links.is_empty()
    }
}

/// `/emojis/(\d+?)\.(png|webp|gif)`: the emoji's id and whether its address
/// says it moves.
pub fn emoji_in(target: &str) -> Option<(String, bool)> {
    let at = target.find("/emojis/")?;
    let rest = &target[at + "/emojis/".len()..];
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 {
        return None;
    }
    let after = &rest[digits..];
    let ext = ["png", "webp", "gif"]
        .into_iter()
        .find(|ext| after.strip_prefix('.').is_some_and(|tail| tail.starts_with(ext)))?;
    Some((rest[..digits].to_owned(), ext == "gif"))
}

/// `/stickers/(\d+?)\.`: the sticker's id.
pub fn sticker_in(target: &str) -> Option<String> {
    let at = target.find("/stickers/")?;
    let rest = &target[at + "/stickers/".len()..];
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    (digits > 0 && rest[digits..].starts_with('.')).then(|| rest[..digits].to_owned())
}

/// A query parameter of an address, decoded (`%20` and `+` as spaces).
pub fn param(target: &str, key: &str) -> Option<String> {
    let query = target.split_once('?')?.1.split('#').next()?;
    query.split('&').find_map(|pair| {
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        (name == key).then(|| decode(value))
    })
}

fn decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        match bytes[at] {
            b'+' => out.push(b' '),
            b'%' if at + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[at + 1..at + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(byte) => {
                        out.push(byte);
                        at += 2;
                    }
                    Err(_) => out.push(b'%'),
                }
            }
            byte => out.push(byte),
        }
        at += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Every link in Discord's text, in order: `[text](https://…)` and bare
/// `http(s)://` addresses (ending at whitespace), outside inline code.
pub fn links(content: &str) -> Vec<Link> {
    let mut found = Vec::new();
    let mut at = 0;
    let bytes = content.as_bytes();
    while at < content.len() {
        let rest = &content[at..];
        if bytes[at] == b'`' {
            // Skip inline code: links in it are words.
            match rest[1..].find('`') {
                Some(end) => at += end + 2,
                None => at += 1,
            }
            continue;
        }
        if bytes[at] == b'['
            && let Some(close) = rest.find("](")
            && close > 1
            && !rest[1..close].contains('\n')
        {
            let target_start = close + 2;
            let tail = &rest[target_start..];
            if (tail.starts_with("https://") || tail.starts_with("http://"))
                && let Some(end) = tail.find(')')
                && !tail[..end].contains(char::is_whitespace)
            {
                let written = &rest[..target_start + end + 1];
                found.push(Link {
                    written: written.to_owned(),
                    target: tail[..end].to_owned(),
                });
                at += written.len();
                continue;
            }
        }
        if (rest.starts_with("https://") || rest.starts_with("http://"))
            && (at == 0 || !content[..at].ends_with(|c: char| c.is_alphanumeric()))
        {
            let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
            let address = rest[..end].trim_end_matches(['.', ',', '!', '?', ')', '>']);
            found.push(Link {
                written: address.to_owned(),
                target: address.to_owned(),
            });
            at += address.len().max(1);
            continue;
        }
        at += rest.chars().next().map_or(1, char::len_utf8);
    }
    found
}

/// The original's `hyperLinkOnlyRegex`: the whole message is one
/// `[text](https://…)`.
fn hyperlink_only(content: &str, links: &[Link]) -> bool {
    matches!(links, [one] if one.written != one.target && one.written == content)
}

/// A custom emoji's name as Discord's markup takes it: letters, digits and
/// `_`, at least two; `FakeNitroEmoji` otherwise, as the original falls back.
fn emoji_name(name: Option<String>) -> String {
    name.map(|name| {
        name.chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
            .take(32)
            .collect::<String>()
    })
    .filter(|name| name.len() >= 2)
    .unwrap_or_else(|| "FakeNitroEmoji".to_owned())
}

/// What the original does to a message's text (`content`, as Discord holds
/// it): the same regexes, and the compound-sentence rule of `transformAst`
/// (one AST node unless compound sentences are on) and `shouldIgnoreEmbed`.
pub fn transform(content: &str, receive: Receive) -> Transform {
    let mut out = Transform::default();
    if !receive.emojis && !receive.stickers {
        return out;
    }
    let content = content.trim();
    let found = links(content);
    if found.is_empty() {
        return out;
    }
    // The text is one link (a bare address alone, or one hyperlink alone),
    // or compound sentences are on.
    let alone = matches!(&found[..], [one] if one.written == content);
    if !receive.compound && !alone && !hyperlink_only(content, &found) {
        return out;
    }
    for link in found {
        if receive.stickers && sticker_in(&link.target).is_some() {
            // The link leaves the text; its picture shows as the sticker.
            out.replace.push((link.written.clone(), String::new()));
            if !out.sticker_links.contains(&link.target) {
                out.sticker_links.push(link.target);
            }
            continue;
        }
        if receive.emojis
            && let Some((id, gif)) = emoji_in(&link.target)
        {
            let animated = gif || param(&link.target, "animated").as_deref() == Some("true");
            let name = emoji_name(param(&link.target, "name"));
            let markup = format!("<{}:{name}:{id}>", if animated { "a" } else { "" });
            out.replace.push((link.written.clone(), markup));
            if !out.hide_links.contains(&link.target) {
                out.hide_links.push(link.target);
            }
        }
    }
    out.replace.dedup();
    out.replace.truncate(32);
    out.hide_links.truncate(MAX_LINKS);
    out.sticker_links.truncate(MAX_LINKS);
    out
}

/// The original's `getWordBoundary`: a space when the character at `at`
/// isn't whitespace (or the text's edge).
fn word_boundary(text: &str, at: Option<usize>) -> &'static str {
    match at.and_then(|at| text[at..].chars().next()) {
        Some(c) if !c.is_whitespace() => " ",
        _ => "",
    }
}

/// How the sending side writes one item: the address, or `[text](address)`.
pub fn written(address: &str, name: &str, hyperlink: bool, text: &str) -> String {
    if hyperlink {
        format!("[{}]({address})", text.replace("{{NAME}}", name))
    } else {
        address.to_owned()
    }
}

/// The address the original sends for a custom emoji:
/// `https://cdn.discordapp.com/emojis/<id>.<webp|gif>?size=N&name=…&lossless=true`
/// (Discord's `getEmojiURL`, then `size`, `name` and `lossless` set).
pub fn emoji_link(id: &str, name: &str, animated: bool, size: u32) -> String {
    let ext = if animated { "gif" } else { "webp" };
    format!(
        "https://cdn.discordapp.com/emojis/{id}.{ext}?size={size}&name={}&lossless=true",
        encode(name)
    )
}

/// The original's `getStickerLink` with `name` and `lossless` set:
/// `https://media.discordapp.net/stickers/<id>.<png|gif>?size=N&name=…&lossless=true`.
pub fn sticker_link(id: &str, name: &str, gif: bool, size: u32) -> String {
    let ext = if gif { "gif" } else { "png" };
    format!(
        "https://media.discordapp.net/stickers/{id}.{ext}?size={size}&name={}&lossless=true",
        encode(name)
    )
}

fn encode(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        match byte {
            // URLSearchParams' own set, as the original's `searchParams.set`.
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'*' => out.push(byte as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// Every `markup` in `text` swapped for `link` ([`swap_emoji`]), in order.
pub fn swap_every(text: &str, markup: &str, link: &str) -> String {
    let mut text = text.to_owned();
    let mut guard = text.matches(markup).count();
    while guard > 0 && text.contains(markup) {
        text = swap_emoji(&text, markup, link);
        guard -= 1;
    }
    text
}

/// The original's `getStickerLink`: a GIF sticker's `.gif`, any other's
/// `.png`.
pub fn sticker_is_gif(format: u64) -> bool {
    format == GIF
}

/// What the original's pre-send (`stickers` set) and pre-edit listeners make of
/// `body`, its locked emoji and its locked sticker, as `send` is set: the
/// sticker first (its link added after the text, a space before it where a
/// word ends there, the sticker taken out), then each emoji, each of its
/// places in the text.
pub fn sending(body: &str, locked_emoji: &[LockedEmoji], sticker: Option<&LockedSticker>, send: &Send) -> Sending {
    let mut body = body.to_owned();
    let mut changed = false;
    let mut sticker_out = false;
    if send.stickers
        && let Some(sticker) = sticker
    {
        if sticker.format == APNG {
            return Sending::Animated(sticker.clone());
        }
        let link = sticker_link(&sticker.id, &sticker.name, sticker_is_gif(sticker.format), send.sticker_size);
        let last = body.char_indices().last().map(|(at, _)| at);
        let boundary = word_boundary(&body, last);
        body = format!("{body}{boundary}{}", written(&link, &sticker.name, send.sticker_links, &send.text));
        changed = true;
        sticker_out = true;
    }
    if send.emoji {
        for emoji in locked_emoji {
            let markup = format!("<{}:{}:{}>", if emoji.animated { "a" } else { "" }, emoji.name, emoji.id);
            if !body.contains(&markup) {
                continue;
            }
            let link = emoji_link(&emoji.id, &emoji.name, emoji.animated, send.emoji_size);
            body = swap_every(&body, &markup, &written(&link, &emoji.name, send.emoji_links, &send.text));
            changed = true;
        }
    }
    if changed { Sending::Changed { body, sticker_out } } else { Sending::Unchanged }
}

/// The original's emoji replacement in a draft: `markup` (`<:name:id>`) at
/// `offset` becomes its link, with a space either side where a word touches.
pub fn swap_emoji(text: &str, markup: &str, link: &str) -> String {
    let Some(offset) = text.find(markup) else {
        return text.to_owned();
    };
    let before = word_boundary(text, offset.checked_sub(1).map(|at| {
        // the previous character's start
        text[..offset].char_indices().last().map_or(at, |(i, _)| i)
    }));
    let after = word_boundary(text, Some(offset + markup.len()).filter(|end| *end < text.len()));
    format!("{}{before}{link}{after}{}", &text[..offset], &text[offset + markup.len()..])
}

impl FakeNitro {
    fn receive(&self) -> Receive {
        Receive {
            emojis: self.host.boolean("transform_emojis"),
            stickers: self.host.boolean("transform_stickers"),
            compound: self.host.boolean("transform_compound_sentence"),
        }
    }

    fn send_settings(&self) -> Send {
        let size = |key: &str, default: u32| self.host.string(key).parse().unwrap_or(default);
        Send {
            emoji: self.host.boolean("enable_emoji_bypass"),
            emoji_size: size("emoji_size", DEFAULT_EMOJI_SIZE),
            stickers: self.host.boolean("enable_sticker_bypass"),
            sticker_size: size("sticker_size", DEFAULT_STICKER_SIZE),
            emoji_links: self.host.boolean("use_emoji_hyper_links"),
            sticker_links: self.host.boolean("use_sticker_hyper_links"),
            text: self.host.string("hyper_link_text"),
        }
    }

    /// The original's patches: the emoji and stickers this account can't use
    /// offered as any other while their bypass is on.
    fn unlock(&mut self) {
        let wanted = (self.host.boolean("enable_emoji_bypass"), self.host.boolean("enable_sticker_bypass"));
        if self.unlocked == Some(wanted) {
            return;
        }
        let options = yapfast_pdk::picker::Options {
            locked_emoji: wanted.0.then_some(true),
            locked_stickers: wanted.1.then_some(true),
            ..Default::default()
        };
        if yapfast_pdk::picker::options(&options).is_ok() {
            self.unlocked = Some(wanted);
        }
    }

    /// The original's `CannotEmbedNoticeModal`.
    fn ask_embed(&self) {
        let checked = self.host.boolean("disable_embed_permission_check");
        ui::dialog(ui::tree([
            ui::row([ui::title("Hold on!")]),
            ui::row([ui::text("You are trying to send/edit a message that contains a FakeNitro emoji or sticker, however you do not have permissions to embed links in the current channel. Are you sure you want to send this message? Your FakeNitro items will appear as a link only.")]),
            ui::row([ui::toggle("dont_show", "Don't show again", checked)]),
            ui::dialog_buttons(Some(("cancel", "Cancel")), ("send", "Send Anyway"), "primary"),
        ]));
    }

    /// The original's notice for an animated sticker without Attach Files.
    fn ask_no_files(&self) {
        ui::dialog(ui::tree([
            ui::row([ui::title("Hold on!")]),
            ui::row([ui::text("You cannot send this message because it contains an animated FakeNitro sticker, and you do not have permissions to attach files in the current channel. Please remove the sticker to proceed.")]),
            ui::dialog_buttons(None, ("ok", "OK"), "primary"),
        ]));
    }

    /// The GIF made, to upload: the original's `promptToUpload`.
    fn ask_upload(&self, name: &str, bytes: usize) {
        ui::dialog(ui::tree([
            ui::row([ui::title("Upload a file")]),
            ui::row([ui::text(&format!("{name} ({} KB), made of the animated sticker.", bytes.div_ceil(1024)))]),
            ui::dialog_buttons(Some(("cancel", "Cancel")), ("upload", "Upload"), "primary"),
        ]));
    }

    /// Starts making the GIF of an animated sticker: its file first, from the
    /// address the original fetches (`getStickerLink`, no name).
    fn make_gif(&mut self, room: &str, sticker: LockedSticker) {
        let url = format!("https://media.discordapp.net/stickers/{}.png?size={}", sticker.id, self.send_settings().sticker_size);
        self.making = Some(Making { room: room.to_owned(), sticker, converter: None });
        if let Some(answer) = self.host.ask(method::MEDIA_GET, json!({ "url": url }), "apng") {
            self.sticker_file(answer);
        }
    }

    /// The animated sticker's file came, or why it didn't.
    fn sticker_file(&mut self, answer: HostReturn) {
        if self.making.is_none() {
            return;
        }
        let bytes = match &answer {
            HostReturn::Ok(value) => value["bytes_base64"].as_str().and_then(yapfast_pdk::wire::base64::decode),
            _ => None,
        };
        let Some(bytes) = bytes else {
            self.making = None;
            ui::toast("Fake Nitro couldn't get the animated sticker.");
            return;
        };
        match apng::Converter::new(bytes, self.send_settings().sticker_size) {
            Ok(converter) => {
                if let Some(making) = self.making.as_mut() {
                    making.converter = Some(converter);
                }
                let _ = timers::after(STEP_MS, "gif");
            }
            Err(why) => {
                self.making = None;
                ui::toast(&format!("Fake Nitro couldn't make the GIF: {why}"));
            }
        }
    }

    /// One step of the GIF; the upload question once it is made.
    fn gif_step(&mut self) {
        let Some(converter) = self.making.as_mut().and_then(|making| making.converter.as_mut()) else { return };
        let step = converter.step();
        let written = converter.written();
        match step {
            // Past what one call carries: it couldn't be sent, so it stops.
            Ok(None) if written > MOST_GIF => {
                self.making = None;
                ui::toast(&format!("Fake Nitro couldn't send the animated sticker: its GIF is past the {} KB one plugin call carries.", MOST_GIF / 1024));
            }
            Ok(None) => {
                let _ = timers::after(STEP_MS, "gif");
            }
            Ok(Some(gif)) => {
                let Some(making) = self.making.take() else { return };
                let name = format!("{}.gif", making.sticker.id);
                self.ask_upload(&name, gif.len());
                self.asking = Some(Asking::Upload { room: making.room, name, gif });
            }
            Err(why) => {
                self.making = None;
                ui::toast(&format!("Fake Nitro couldn't make the GIF: {why}"));
            }
        }
    }

    /// The original's pre-send and pre-edit listeners.
    fn intercept(&mut self, hook: &HookRequest) -> HookOutcome {
        let Some(draft) = hook.draft() else {
            return HookOutcome::unchanged();
        };
        let edit = hook.hook == HookKind::MessagePreEdit;
        let send = self.send_settings();
        // `stickerIds[0]`, when it is one this account can't send.
        let sticker = draft
            .stickers
            .as_ref()
            .and_then(|ids| ids.first())
            .and_then(|id| draft.locked_stickers.iter().find(|sticker| &sticker.id == id));
        let sticker = if edit { None } else { sticker };
        let (body, sticker_out) = match sending(&draft.body, &draft.locked_emoji, sticker, &send) {
            Sending::Unchanged => return HookOutcome::unchanged(),
            Sending::Animated(sticker) => {
                // Not sent: a GIF of it is offered instead, or, without
                // Attach Files, the reason. A sticker's draft with nothing
                // left in it sends nothing.
                if draft.attach_files == Some(false) {
                    self.ask_no_files();
                    self.asking = Some(Asking::NoFiles);
                } else {
                    self.make_gif(&draft.room, sticker);
                }
                return HookOutcome::changed_draft(Draft {
                    body: String::new(),
                    stickers: Some(Vec::new()),
                    ..draft.clone()
                });
            }
            Sending::Changed { body, sticker_out } => (body, sticker_out),
        };
        let mut changed = Draft { body, ..draft.clone() };
        if sticker_out {
            changed.stickers = Some(Vec::new());
        }
        let anyway = edit && self.edit_anyway.as_deref() == Some(changed.body.as_str());
        if anyway {
            self.edit_anyway = None;
        }
        if !anyway && !self.host.boolean("disable_embed_permission_check") && draft.embed_links == Some(false) {
            self.ask_embed();
            let typed = draft.stickers.is_none();
            self.asking = Some(Asking::Embed { room: draft.room.clone(), body: changed.body.clone(), edit, typed });
            // A sticker's own draft stops by sending nothing; a typed message
            // or an edit stops, its text kept, until the answer.
            if draft.stickers.is_some() {
                return HookOutcome::changed_draft(Draft {
                    body: String::new(),
                    stickers: Some(Vec::new()),
                    ..draft.clone()
                });
            }
            return HookOutcome::block("Fake Nitro is asking before this goes.");
        }
        HookOutcome::changed_draft(changed)
    }

    /// A press in the dialog.
    fn pressed(&mut self, id: &str) {
        match id {
            "dont_show" => {
                let on = !self.host.boolean("disable_embed_permission_check");
                self.host.set("disable_embed_permission_check", on);
                self.ask_embed();
            }
            "send" => {
                ui::clear_slot("dialog");
                match self.asking.take() {
                    Some(Asking::Embed { room, body, edit: false, typed }) => {
                        // The text the composer kept when the send stopped
                        // goes now, as the original's send goes on.
                        if typed {
                            kit::post(method::COMPOSER_SET_DRAFT, json!({ "room": room, "body": "" }));
                        }
                        kit::post(method::MESSAGES_SEND, json!({ "room": room, "body": body }));
                    }
                    Some(Asking::Embed { body, edit: true, .. }) => {
                        self.edit_anyway = Some(body);
                        ui::toast("Press Enter again to save the edit.");
                    }
                    _ => {}
                }
            }
            "upload" => {
                ui::clear_slot("dialog");
                if let Some(Asking::Upload { room, name, gif }) = self.asking.take() {
                    if gif.len() > MOST_GIF {
                        ui::toast(&format!("Fake Nitro couldn't send the animated sticker: its GIF is past the {} KB one plugin call carries.", MOST_GIF / 1024));
                        return;
                    }
                    let file = json!({ "name": name, "bytes_base64": yapfast_pdk::wire::base64::encode(&gif) });
                    kit::post(method::MESSAGES_SEND, json!({ "room": room, "body": "", "attachments": [file] }));
                }
            }
            "cancel" | "ok" => {
                ui::clear_slot("dialog");
                self.asking = None;
            }
            _ => {}
        }
    }
}

impl Decorate for FakeNitro {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        let found = transform(&request.body_raw, self.receive());
        if found.is_empty() {
            return None;
        }
        let replace: Vec<Value> = found
            .replace
            .iter()
            .map(|(from, to)| json!({ "from": from, "to": to }))
            .collect();
        let mut answer = json!({ "replace": replace });
        if !found.hide_links.is_empty() {
            answer["hide_links"] = json!(found.hide_links);
        }
        if !found.sticker_links.is_empty() {
            answer["sticker_links"] = json!(found.sticker_links);
        }
        Some(answer)
    }
}

impl Plugin for FakeNitro {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // Read now, in activate's 2 s, not one by one inside a 16 ms decoration.
        self.host.read_all();
        self.unlock();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            kit::redecorate();
            self.unlock();
        }
        for (tag, answer) in answers.replies {
            if tag == "apng" {
                self.sticker_file(answer);
            }
        }
    }

    fn hook(&mut self, _ctx: &Context<'_>, hook: HookRequest) -> Result<HookOutcome> {
        Ok(self.intercept(&hook))
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag == "gif" {
            self.gif_step();
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Widget { slot, id, .. } if slot == "dialog" => self.pressed(&id),
            Input::Dismissed { slot } if slot == "dialog" => self.asking = None,
            _ => {}
        }
    }
}

yapfast_plugin!(FakeNitro);
kit::export!(decorate: FakeNitro);

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Receive = Receive { emojis: true, stickers: true, compound: false };

    #[test]
    fn manifest_parses() {
        let manifest: Value = yapfast_pdk::json::from_str(MANIFEST).expect("the manifest is JSON");
        assert!(manifest["settings"].is_array());
    }

    #[test]
    fn a_fake_emoji_alone_becomes_the_emoji_and_its_picture_hides() {
        let link = "https://cdn.discordapp.com/emojis/1234.webp?size=48&name=pog&lossless=true";
        let found = transform(link, ALL);
        assert_eq!(found.replace, [(link.to_owned(), "<:pog:1234>".to_owned())]);
        assert_eq!(found.hide_links, [link]);
        let gif = "https://cdn.discordapp.com/emojis/9.gif?size=48&name=dance";
        assert_eq!(transform(gif, ALL).replace[0].1, "<a:dance:9>");
        let flagged = "https://cdn.discordapp.com/emojis/9.webp?size=48&animated=true";
        assert_eq!(transform(flagged, ALL).replace[0].1, "<a:FakeNitroEmoji:9>");
    }

    #[test]
    fn a_hyperlink_alone_counts_as_alone() {
        let text = "[pog](https://cdn.discordapp.com/emojis/1234.webp?size=48&name=pog)";
        let found = transform(text, ALL);
        assert_eq!(found.replace, [(text.to_owned(), "<:pog:1234>".to_owned())]);
    }

    #[test]
    fn a_sentence_is_left_alone_unless_compound_sentences_are_on() {
        let text = "look https://cdn.discordapp.com/emojis/1.png?name=pog wow";
        assert!(transform(text, ALL).is_empty());
        let found = transform(text, Receive { compound: true, ..ALL });
        assert_eq!(found.replace[0].1, "<:pog:1>");
    }

    #[test]
    fn a_sticker_link_leaves_the_text_and_shows_as_a_sticker() {
        let link = "https://media.discordapp.net/stickers/749054660769218631.png?size=160&name=Wave";
        let found = transform(link, ALL);
        assert_eq!(found.replace, [(link.to_owned(), String::new())]);
        assert_eq!(found.sticker_links, [link]);
        assert!(transform(link, Receive { stickers: false, ..ALL }).is_empty());
    }

    #[test]
    fn other_links_and_code_are_untouched() {
        assert!(transform("https://example.com/emoji.png", ALL).is_empty());
        assert!(transform("`https://cdn.discordapp.com/emojis/1.png`", ALL).is_empty());
        assert!(transform("https://cdn.discordapp.com/emojis/1.png", Receive { emojis: false, ..ALL }).is_empty());
    }

    #[test]
    fn sending_writes_the_originals_links() {
        let link = emoji_link("12", "pog", false, DEFAULT_EMOJI_SIZE);
        assert_eq!(link, "https://cdn.discordapp.com/emojis/12.webp?size=48&name=pog&lossless=true");
        assert_eq!(written(&link, "pog", true, "{{NAME}}"), format!("[pog]({link})"));
        assert_eq!(
            sticker_link("7", "Wave Hi", false, DEFAULT_STICKER_SIZE),
            "https://media.discordapp.net/stickers/7.png?size=160&name=Wave+Hi&lossless=true"
        );
        assert_eq!(swap_emoji("hi<:pog:12>there", "<:pog:12>", "L"), "hi L there");
        assert_eq!(swap_emoji("hi <:pog:12>", "<:pog:12>", "L"), "hi L");
        // A link sent round-trips into the emoji on the receiving side.
        assert_eq!(transform(&link, ALL).replace[0].1, "<:pog:12>");
    }

    fn emoji(id: &str, name: &str, animated: bool) -> LockedEmoji {
        LockedEmoji { id: id.to_owned(), name: name.to_owned(), animated, server: "10".to_owned() }
    }

    fn sticker(id: &str, name: &str, format: u64) -> LockedSticker {
        LockedSticker { id: id.to_owned(), name: name.to_owned(), format, server: "30".to_owned() }
    }

    #[test]
    fn locked_emoji_become_their_links_where_they_are_written() {
        let locked = [emoji("5", "wave", false), emoji("3", "dance", true)];
        let out = sending("hi <:wave:5>and<a:dance:3> <:pog:4> <:wave:5>", &locked, None, &Send::default());
        let wave = format!("[wave]({})", emoji_link("5", "wave", false, 48));
        let dance = format!("[dance]({})", emoji_link("3", "dance", true, 48));
        assert_eq!(
            out,
            Sending::Changed { body: format!("hi {wave} and {dance} <:pog:4> {wave}"), sticker_out: false },
            "each place, a space where a word touches; a usable emoji stays"
        );
        let plain = sending("<:wave:5>", &locked, None, &Send { emoji_links: false, emoji_size: 96, ..Send::default() });
        assert_eq!(plain, Sending::Changed { body: emoji_link("5", "wave", false, 96), sticker_out: false });
        let text = Send { text: "{{NAME}}!".to_owned(), ..Send::default() };
        assert!(matches!(sending("<:wave:5>", &locked, None, &text), Sending::Changed { body, .. } if body.starts_with("[wave!](")));
    }

    #[test]
    fn nothing_changes_with_the_bypass_off_or_nothing_locked() {
        let locked = [emoji("5", "wave", false)];
        assert_eq!(sending("<:wave:5>", &locked, None, &Send { emoji: false, ..Send::default() }), Sending::Unchanged);
        assert_eq!(sending("<:pog:4> hi", &[], None, &Send::default()), Sending::Unchanged);
        let hi = sticker("7", "Hi", 1);
        assert_eq!(sending("", &[], Some(&hi), &Send { stickers: false, ..Send::default() }), Sending::Unchanged);
    }

    #[test]
    fn a_locked_sticker_goes_as_its_link_after_the_text() {
        let hi = sticker("7", "Hi", 1);
        let link = format!("[Hi]({})", sticker_link("7", "Hi", false, 160));
        assert_eq!(sending("", &[], Some(&hi), &Send::default()), Sending::Changed { body: link.clone(), sticker_out: true });
        assert_eq!(
            sending("look", &[], Some(&hi), &Send::default()),
            Sending::Changed { body: format!("look {link}"), sticker_out: true }
        );
        let gif = sticker("8", "Dance", GIF);
        assert_eq!(
            sending("", &[], Some(&gif), &Send { sticker_links: false, sticker_size: 320, ..Send::default() }),
            Sending::Changed { body: sticker_link("8", "Dance", true, 320), sticker_out: true }
        );
        assert!(sticker_link("8", "Dance", true, 320).starts_with("https://media.discordapp.net/stickers/8.gif?size=320&"));
    }

    #[test]
    fn an_animated_sticker_is_made_a_gif_not_linked() {
        let apng = sticker("9", "Bounce", APNG);
        assert_eq!(sending("", &[], Some(&apng), &Send::default()), Sending::Animated(apng));
    }

    #[test]
    fn names_are_written_as_url_search_params_writes_them() {
        assert!(emoji_link("1", "a b*c~", false, 48).contains("&name=a+b*c%7E&"));
    }
}
