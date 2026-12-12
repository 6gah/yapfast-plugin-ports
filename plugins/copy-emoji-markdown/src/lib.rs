//! Copy Emoji Markdown: copies an emoji as the text Discord writes for it,
//! `<:name:id>` (or `<a:name:id>` for an animated one).
//!
//! Re-implemented from the behaviour of Vencord's CopyEmojiMarkdown (GPL-3.0);
//! no code of it is used. Vencord adds its row to the emoji picker's menu;
//! Yapfast has a menu on an emoji (`emoji`, named by `name:id` for a custom
//! one, the character for a standard one) and on a message, so the port adds
//! its row to both. A message's custom emoji come from its Discord text
//! (`body_raw`, `<:name:id>`).
//!
//! The names of standard emoji (`:alien:`) are Discord's, from Yapfast's own
//! table (emojibase-data, MIT) over the `emojis` crate's GitHub shortcodes
//! (MIT or Apache-2.0, Unicode-3.0), in `names.tsv`.

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const NAMES: &str = include_str!("names.tsv");

/// One emoji, as it can be copied.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Emoji {
    Custom { name: String, id: String, animated: bool },
    Standard(String),
}

/// The custom emoji written in a text as `<:name:id>` or `<a:name:id>`.
fn custom_at(text: &str) -> Option<(Emoji, usize)> {
    let rest = text.strip_prefix('<')?;
    let (animated, rest) = match rest.strip_prefix("a:") {
        Some(rest) => (true, rest),
        None => (false, rest.strip_prefix(':')?),
    };
    let close = rest.find('>')?;
    let (name, id) = rest[..close].split_once(':')?;
    let fits = !name.is_empty()
        && name.len() <= 32
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'~')
        && kit::text::is_snowflake(id);
    let used = text.len() - rest.len() + close + 1;
    fits.then(|| (Emoji::Custom { name: plain_name(name), id: id.to_owned(), animated }, used))
}

/// A name without the `~1` Discord's picker adds to a second emoji of the
/// same name.
fn plain_name(name: &str) -> String {
    match name.rsplit_once('~') {
        Some((base, digits)) if !base.is_empty() && !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) => base.to_owned(),
        _ => name.to_owned(),
    }
}

const TONES: [char; 5] = ['\u{1F3FB}', '\u{1F3FC}', '\u{1F3FD}', '\u{1F3FE}', '\u{1F3FF}'];

/// The table of Discord's names, by the emoji without U+FE0F.
pub struct Names {
    rows: Vec<(&'static str, &'static str)>,
    longest: usize,
}

impl Names {
    pub fn load() -> Self {
        let mut rows: Vec<(&str, &str)> = NAMES.lines().filter_map(|line| line.split_once('\t')).collect();
        rows.sort_unstable();
        let longest = rows.iter().map(|(glyph, _)| glyph.chars().count()).max().unwrap_or(1);
        Names { rows, longest }
    }

    fn find(&self, glyph: &str) -> Option<&'static str> {
        self.rows.binary_search_by_key(&glyph, |(g, _)| g).ok().map(|at| self.rows[at].1)
    }

    /// Discord's name for a standard emoji, with `_toneN` for a skin tone.
    pub fn name_of(&self, emoji: &str) -> Option<String> {
        let plain: String = emoji.chars().filter(|c| *c != '\u{FE0F}').collect();
        if let Some(name) = self.find(&plain) {
            return Some(name.to_owned());
        }
        let tone = plain.chars().find_map(|c| TONES.iter().position(|t| *t == c))?;
        let base: String = plain.chars().filter(|c| !TONES.contains(c)).collect();
        self.find(&base).map(|name| format!("{name}_tone{}", tone + 1))
    }

    /// The standard emoji in a text, longest first at each place, with the
    /// skin tone that follows one.
    pub fn standard_in(&self, text: &str) -> Vec<String> {
        let chars: Vec<char> = text.chars().filter(|c| *c != '\u{FE0F}').collect();
        let mut out = Vec::new();
        let mut at = 0;
        while at < chars.len() {
            let mut matched = 0;
            for length in (1..=self.longest.min(chars.len() - at)).rev() {
                let piece: String = chars[at..at + length].iter().collect();
                if self.find(&piece).is_some() {
                    matched = length;
                    break;
                }
            }
            if matched == 0 {
                at += 1;
                continue;
            }
            let mut end = at + matched;
            if chars.get(end).is_some_and(|c| TONES.contains(c)) {
                end += 1;
            }
            // A ZWJ sequence with a tone in it, such as 🧑🏽‍💻, the table
            // holds without one: take the rest of the sequence too.
            while chars.get(end) == Some(&'\u{200D}') && end + 1 < chars.len() {
                end += 2;
                if chars.get(end).is_some_and(|c| TONES.contains(c)) {
                    end += 1;
                }
            }
            out.push(chars[at..end].iter().collect());
            at = end;
        }
        out
    }
}

/// What to copy, as the settings say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Style<'a> {
    pub format: &'a str,
    pub unicode: bool,
    pub size: u32,
}

/// An emoji as text to copy.
pub fn written(emoji: &Emoji, style: Style<'_>, names: &Names) -> String {
    match emoji {
        Emoji::Custom { name, id, animated } => match style.format {
            "url" => format!("{}?size={}", yapfast_pdk::discord::emoji_url(id, *animated), style.size),
            "id" => id.clone(),
            "name" => format!(":{name}:"),
            _ => format!("<{}:{name}:{id}>", if *animated { "a" } else { "" }),
        },
        Emoji::Standard(glyph) => {
            let named = || names.name_of(glyph).map(|name| format!(":{name}:"));
            match style.format {
                "name" => named().unwrap_or_else(|| glyph.clone()),
                _ if style.unicode => glyph.clone(),
                _ => named().unwrap_or_else(|| glyph.clone()),
            }
        }
    }
}

/// Every emoji in a message's text, custom ones and (when asked) standard
/// ones, in order and each once.
pub fn emoji_in(text: &str, standard: bool, names: &Names) -> Vec<Emoji> {
    let mut out: Vec<Emoji> = Vec::new();
    let mut plain = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('<') {
        plain.push_str(&rest[..open]);
        match custom_at(&rest[open..]) {
            Some((emoji, used)) => {
                if !out.contains(&emoji) {
                    out.push(emoji);
                }
                plain.push(' ');
                rest = &rest[open + used..];
            }
            None => {
                plain.push('<');
                rest = &rest[open + 1..];
            }
        }
    }
    plain.push_str(rest);
    if standard {
        for glyph in names.standard_in(&plain) {
            let emoji = Emoji::Standard(glyph);
            if !out.contains(&emoji) {
                out.push(emoji);
            }
        }
    }
    out
}

#[derive(Default)]
struct CopyEmoji {
    host: Host,
    names: Option<Names>,
    room: String,
    /// What the open dialog offers, by row.
    offered: Vec<Emoji>,
    /// A copy that was refused, for the window's Copy.
    again: Option<String>,
}

impl CopyEmoji {
    /// The page: the manifest's settings in groups.
    fn page(&self) {
        let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
        let mut rows = ui::group("Emoji", [form(&["copy_unicode", "format", "size"])]);
        rows.extend(ui::group("Messages", [form(&["message_standard", "several", "toast"])]));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn names(&mut self) -> &Names {
        self.names.get_or_insert_with(Names::load)
    }

    fn style(&self) -> (String, bool, u32) {
        (
            self.host.string("format"),
            self.host.boolean("copy_unicode"),
            self.host.string("size").parse().unwrap_or(48),
        )
    }

    fn text_of(&mut self, emoji: &Emoji) -> String {
        let (format, unicode, size) = self.style();
        let style = Style { format: &format, unicode, size };
        let names = self.names.get_or_insert_with(Names::load);
        written(emoji, style, names)
    }

    /// Copies; when the copy is refused (the click is a few seconds old by
    /// the time every server was read), a window with Copy does it.
    fn copy(&mut self, text: &str, what: &str) {
        match self.host.ask(method::CLIPBOARD_WRITE, json!({ "text": text }), "copy") {
            Some(HostReturn::Denied { .. }) => {
                self.again = Some(text.to_owned());
                ui::dialog(ui::tree([
                    ui::row([ui::title("Ready to copy")]),
                    ui::row([ui::code(&ui::clip(text, 2000))]),
                    ui::end_buttons([ui::primary("copy.again", "Copy")]),
                ]));
            }
            Some(HostReturn::Error { message }) => ui::toast(&format!("Couldn't copy: {message}")),
            _ => {
                if self.host.boolean("toast") {
                    // One emoji as markdown: Vencord's own toast word for word.
                    if what == ui::clip(text, 120) && self.host.string("format") == "markdown" {
                        ui::toast("Success! Copied emoji markdown.");
                    } else {
                        ui::toast(&format!("Copied {what}"));
                    }
                }
            }
        }
    }

    fn copy_emoji(&mut self, emoji: &Emoji) {
        let text = self.text_of(emoji);
        let shown = ui::clip(&text, 120);
        self.copy(&text, &shown);
    }

    /// An emoji's or a reaction's right-click. The host names a custom emoji
    /// `name:id` and its menu input carries it as `emoji` (with whether it
    /// moves); a standard one is the character itself.
    fn reaction(&mut self, key: &str, emoji: Option<&yapfast_pdk::discord::Emoji>) {
        let key = key.trim();
        if key.is_empty() {
            return;
        }
        // A custom emoji named `a` comes as `a:<id>`, which reads like the
        // animated prefix with no name: keep it a plain custom emoji.
        let named_a = key.rsplit_once(':').filter(|(name, id)| !name.is_empty() && !name.contains(':') && kit::text::is_snowflake(id)).map(|(name, id)| yapfast_pdk::discord::Emoji {
            name: name.to_owned(),
            id: Some(id.to_owned()),
            animated: false,
            key: key.to_owned(),
            url: None,
        });
        let parsed = emoji.cloned().or_else(|| yapfast_pdk::discord::Emoji::parse(key)).filter(|found| found.id.is_some() || named_a.is_none());
        match parsed.or(named_a) {
            Some(found) => match found.id {
                Some(id) => self.copy_emoji(&Emoji::Custom { name: plain_name(&found.name), id, animated: found.animated }),
                None => self.copy_emoji(&Emoji::Standard(found.key)),
            },
            // `:name:` says no id: there is nothing but the name to copy.
            None => {
                let what = format!("{key}: no ID came with this emoji");
                let toast = self.host.boolean("toast");
                self.copy(key, &what);
                if !toast {
                    ui::toast(&what);
                }
            }
        }
    }

    /// A dialog of emoji to copy, one row each, and Copy all.
    fn offer(&mut self, title: &str, emoji: Vec<Emoji>, places: Option<Vec<String>>) {
        let mut rows = vec![ui::row([ui::title(title)])];
        for (index, one) in emoji.iter().enumerate() {
            let text = self.text_of(one);
            // A custom emoji shows its picture from Discord's CDN; a standard
            // one is named by its :shortcode:, what is copied under it.
            let (picture, shown) = match one {
                Emoji::Standard(glyph) => {
                    let names = self.names.get_or_insert_with(Names::load);
                    (String::new(), names.name_of(glyph).map_or_else(|| glyph.clone(), |name| format!(":{name}:")))
                }
                Emoji::Custom { name, id, animated } => {
                    (format!("{}?size=48", yapfast_pdk::discord::emoji_url(id, *animated)), format!(":{name}:"))
                }
            };
            // Several servers' emoji of one name: the server names the row.
            let name = places.as_ref().and_then(|p| p.get(index)).filter(|p| !p.is_empty()).cloned().unwrap_or(shown);
            let mut entry = ui::list_row(&picture, &name, &ui::clip(&text, 200), false, [ui::ghost(&format!("copy.{index}"), "Copy")]);
            // A standard emoji has no picture to fetch: a set size makes the host
            // keep the picture's box (an initial), so every name lines up.
            entry["width"] = json!(32);
            rows.push(ui::row([entry]));
        }
        if emoji.len() > 1 && places.is_none() {
            rows.push(ui::end_buttons([ui::primary("copy.all", "Copy all")]));
        }
        self.offered = emoji;
        ui::dialog(ui::tree(rows));
    }

    /// The open conversation: the last one selected (a plugin that starts with one
    /// open hears of it first, with `start: true`).
    fn open_room(&mut self) -> String {
        self.room.clone()
    }

    fn message(&mut self, message: &str) {
        let room = self.open_room();
        if let Some(answer) = self.host.ask(method::MESSAGES_GET, json!({ "room": room, "message": message }), "message") {
            self.reply("message", answer);
        }
    }

    fn listed(&mut self, message: &Value) {
        // Discord's text, where a custom emoji is `<:name:id>`.
        let body = message["body_raw"].as_str().filter(|raw| !raw.is_empty()).or(message["body"].as_str()).unwrap_or_default().to_owned();
        let standard = self.host.boolean("message_standard");
        let found = emoji_in(&body, standard, self.names());
        self.finish_listing(found);
    }

    fn finish_listing(&mut self, found: Vec<Emoji>) {
        match found.len() {
            0 => ui::toast("No emoji in that message's text"),
            1 => self.copy_emoji(&found[0]),
            _ if self.host.string("several") == "all" => self.copy_all(&found),
            _ => self.offer("Emoji in this message", found, None),
        }
    }

    fn copy_all(&mut self, all: &[Emoji]) {
        let text: Vec<String> = all.iter().map(|one| self.text_of(one)).collect();
        let separator = if self.host.string("format") == "url" { "\n" } else { " " };
        let joined = text.join(separator);
        self.copy(&joined, &format!("{} emoji", all.len()));
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        if tag == "message" {
            match answer {
                HostReturn::Ok(message) => self.listed(&message),
                HostReturn::Error { message } | HostReturn::Denied { reason: message } => {
                    ui::toast(&format!("Couldn't read that message: {message}"))
                }
                _ => {}
            }
            return;
        }
        if tag == "copy" {
            if let HostReturn::Denied { reason } | HostReturn::Error { message: reason } = answer {
                ui::toast(&format!("Couldn't copy: {reason}"));
            }
            return;
        }
    }
}

impl Plugin for CopyEmoji {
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

    fn input(&mut self, ctx: &Context<'_>, input: Input) {
        match input {
            Input::Widget { slot, id, .. } if slot == "settings.page" => {
                if id == "#opened" {
                    self.page();
                }
            }
            Input::Menu { action, target } => match action.as_str() {
                "reaction" => self.reaction(&target, ctx.emoji()),
                "message" => self.message(&target),
                _ => {}
            },
            Input::Widget { slot, id, .. } if slot == "dialog" => {
                let offered = self.offered.clone();
                if id == "copy.again" {
                    if let Some(text) = self.again.take() {
                        self.copy(&text, "it");
                    }
                } else if id == "copy.all" {
                    self.copy_all(&offered);
                } else if let Some(one) = id.strip_prefix("copy.").and_then(|n| n.parse::<usize>().ok()).and_then(|n| offered.get(n)) {
                    self.copy_emoji(one);
                }
            }
            _ => {}
        }
    }
}

yapfast_plugin!(CopyEmoji);

#[cfg(test)]
mod tests {
    use super::*;

    fn style(format: &str, unicode: bool) -> Style<'_> {
        Style { format, unicode, size: 48 }
    }

    #[test]
    fn written_forms() {
        let names = Names::load();
        let cozy = Emoji::Custom { name: "blobcatcozy".into(), id: "1026533070955872337".into(), animated: false };
        let party = Emoji::Custom { name: "party".into(), id: "1026533070955872338".into(), animated: true };
        assert_eq!(written(&cozy, style("markdown", true), &names), "<:blobcatcozy:1026533070955872337>");
        assert_eq!(written(&party, style("markdown", true), &names), "<a:party:1026533070955872338>");
        assert_eq!(written(&party, style("url", true), &names), "https://cdn.discordapp.com/emojis/1026533070955872338.gif?size=48");
        assert_eq!(written(&cozy, style("id", true), &names), "1026533070955872337");
        assert_eq!(written(&cozy, style("name", true), &names), ":blobcatcozy:");
        let alien = Emoji::Standard("👽".into());
        assert_eq!(written(&alien, style("markdown", true), &names), "👽");
        assert_eq!(written(&alien, style("markdown", false), &names), ":alien:");
        assert_eq!(names.name_of("👍🏽").as_deref(), Some("thumbsup_tone3"));
        assert_eq!(names.name_of("🙂").as_deref(), Some("slight_smile"));
        assert_eq!(names.name_of("❤️").as_deref(), Some("heart"));
        assert_eq!(names.name_of("x"), None);
    }

    #[test]
    fn found_in_text() {
        let names = Names::load();
        let found = emoji_in("hi <:cozy~1:1026533070955872337> and <a:party:1026533070955872338> 👍🏽 ok <:cozy:1026533070955872337> <not:an:emoji> 🇫🇷", true, &names);
        assert_eq!(
            found,
            vec![
                Emoji::Custom { name: "cozy".into(), id: "1026533070955872337".into(), animated: false },
                Emoji::Custom { name: "party".into(), id: "1026533070955872338".into(), animated: true },
                Emoji::Standard("👍🏽".into()),
                Emoji::Standard("🇫🇷".into()),
            ]
        );
        assert_eq!(emoji_in("👍 text", false, &names), vec![]);
        assert_eq!(emoji_in("<<:a:", true, &names), vec![]);
    }
}
