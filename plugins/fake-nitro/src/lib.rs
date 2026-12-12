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
//! Sending (the original's pre-send listener): [`emoji_link`] and
//! [`sticker_link`] build the links it sends, with `size`, `name` and
//! `lossless`, as a `[{{NAME}}](link)` hyperlink when asked. Yapfast does not
//! yet let a plugin pick an emoji or sticker the account can't use, so these
//! are not wired to a hook (port.json `differs`).

use kit::Host;
use kit::{Decorate, DecorateRequest};
use yapfast_pdk::json::{json, Value};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// The original's `DEFAULT_EMOJI_SIZE` and `DEFAULT_STICKER_SIZE`.
pub const DEFAULT_EMOJI_SIZE: u32 = 48;
pub const DEFAULT_STICKER_SIZE: u32 = 160;
/// A decoration names at most this many links (the host's cap).
const MAX_LINKS: usize = 16;

#[derive(Default)]
struct FakeNitro {
    host: Host,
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
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(byte as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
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
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        if self.host.absorb(ctx).touched() {
            kit::redecorate();
        }
    }

    fn hook(&mut self, _ctx: &Context<'_>, _hook: HookRequest) -> Result<HookOutcome> {
        // Sending waits on the host: see the crate's notes.
        Ok(HookOutcome::unchanged())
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
}
