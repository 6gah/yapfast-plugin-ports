//! The expression picker and the `:` suggestions (host-apis-b):
//! `ui.picker_options` (with `ui.modify`) changes how they behave while the
//! plugin runs, `ui.set_suggestions` (no capability) offers the plugin's own
//! suggestions among the emoji, and the `expression_pick` event (with
//! `drafts.read`, a gesture) says what the person picked.
//!
//! ```ignore
//! PickerOptions::new().gif_pick(Pick::Insert).hide_unavailable(true).send();
//! kit::picker::suggestions([Suggestion::new("shrug", "¯\\_(ツ)_/¯").detail("shrug")]).call();
//! if let Some(pick) = ExpressionPick::read(&event.payload) { /* pick.kind, pick.id, pick.inserted */ }
//! ```

use serde::{Deserialize, Serialize};
use yapfast_pdk::json::{self, Value, json};
use yapfast_pdk::wire::method;

use crate::request::Request;
use crate::ui;

/// What a picked GIF or sticker does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    /// Sent, as Yapfast does.
    Send,
    /// Its link goes into the composer, as Shift and a pick does.
    Insert,
}

impl Pick {
    pub fn name(self) -> &'static str {
        match self {
            Pick::Send => "send",
            Pick::Insert => "insert",
        }
    }
}

/// Which emoji `:` suggests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Suggest {
    /// Every server's.
    All,
    /// Unicode's alone.
    Unicode,
    /// Unicode's and the open server's.
    Here,
}

impl Suggest {
    pub fn name(self) -> &'static str {
        match self {
            Suggest::All => "all",
            Suggest::Unicode => "unicode",
            Suggest::Here => "here",
        }
    }

    /// A select setting's word, any case.
    pub fn parse(word: &str) -> Option<Self> {
        match word.trim().to_ascii_lowercase().as_str() {
            "all" => Some(Suggest::All),
            "unicode" => Some(Suggest::Unicode),
            "here" => Some(Suggest::Here),
            _ => None,
        }
    }
}

/// `ui.picker_options`: each field left unset stays as Yapfast has it, and
/// the first plugin to set one wins.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct PickerOptions {
    #[serde(skip_serializing_if = "Option::is_none")]
    gif_pick: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sticker_pick: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    hide_unavailable: Option<bool>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    hide_servers: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    suggest: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    favourites_first: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    gif_tab: Option<&'static str>,
}

impl PickerOptions {
    /// The most servers `hide_servers` names.
    pub const SERVERS: usize = 512;

    pub fn new() -> Self {
        Self::default()
    }

    pub fn gif_pick(mut self, pick: Pick) -> Self {
        self.gif_pick = Some(pick.name());
        self
    }

    /// A picked sticker's link (`media.discordapp.net/stickers/<id>.webp`)
    /// into the composer, or sent.
    pub fn sticker_pick(mut self, pick: Pick) -> Self {
        self.sticker_pick = Some(pick.name());
        self
    }

    /// Emoji this account can't use where it is leave the picker.
    pub fn hide_unavailable(mut self, hide: bool) -> Self {
        self.hide_unavailable = Some(hide);
        self
    }

    /// Those servers' emoji leave the picker and the suggestions (ids, as
    /// `servers.list` names them); empty and over-long ids are left out.
    pub fn hide_servers<S: AsRef<str>>(mut self, servers: impl IntoIterator<Item = S>) -> Self {
        self.hide_servers = servers
            .into_iter()
            .map(|server| server.as_ref().trim().to_owned())
            .filter(|server| !server.is_empty() && server.len() <= 128)
            .take(Self::SERVERS)
            .collect();
        self
    }

    pub fn suggest(mut self, suggest: Suggest) -> Self {
        self.suggest = Some(suggest.name());
        self
    }

    /// The account's favourite emoji first among the suggestions.
    pub fn favourites_first(mut self, first: bool) -> Self {
        self.favourites_first = Some(first);
        self
    }

    /// The GIF tab opens on the favourites (`true`) or trending.
    pub fn gif_tab_favourites(mut self, favourites: bool) -> Self {
        self.gif_tab = Some(if favourites { "favourites" } else { "trending" });
        self
    }

    /// `ui.picker_options` with these; all unset takes the plugin's back.
    pub fn request(&self) -> Request {
        Request::new(method::UI_PICKER_OPTIONS, self)
    }

    pub fn send(&self) -> bool {
        self.request().done()
    }
}

/// One suggestion of the plugin's own after `:`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Suggestion {
    pub name: String,
    pub insert: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub detail: String,
}

impl Suggestion {
    pub const NAME_CHARS: usize = 32;
    pub const INSERT_CHARS: usize = 2000;
    pub const DETAIL_CHARS: usize = 64;

    /// `name` is what `:` and the typing match: 2 to 32 letters, digits, `_`,
    /// `-` or `+` (others are dropped, the colons round it too); `insert`
    /// what choosing it writes, 1 to 2000 characters.
    pub fn new(name: &str, insert: &str) -> Self {
        let name: String = name
            .trim()
            .trim_matches(':')
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || "_+-".contains(*c))
            .take(Self::NAME_CHARS)
            .collect();
        Suggestion { name, insert: insert.chars().take(Self::INSERT_CHARS).collect(), detail: String::new() }
    }

    /// Words beside its name, up to 64 characters.
    pub fn detail(mut self, detail: &str) -> Self {
        self.detail = ui::clip(detail.trim(), Self::DETAIL_CHARS);
        self
    }

    /// Whether Yapfast takes it.
    pub fn usable(&self) -> bool {
        self.name.chars().count() >= 2 && !self.insert.is_empty()
    }
}

/// The most suggestions a plugin offers.
pub const SUGGESTIONS: usize = 512;

/// `ui.set_suggestions`, in place of the plugin's last list; ones Yapfast
/// wouldn't take and those past 512 are left out (one bad item refuses the
/// whole list there). An empty list takes them away.
pub fn suggestions(items: impl IntoIterator<Item = Suggestion>) -> Request {
    let items: Vec<Suggestion> = items.into_iter().filter(Suggestion::usable).take(SUGGESTIONS).collect();
    Request::new(method::UI_SET_SUGGESTIONS, json!({ "items": items }))
}

/// What the person picked (`expression_pick`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct ExpressionPick {
    /// `emoji`, `sticker` or `gif`.
    pub kind: String,
    /// An emoji's picker key (the emoji, or `name:id`), a sticker's or GIF's id.
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    /// A sticker's or GIF's address.
    #[serde(default)]
    pub url: Option<String>,
    /// It went into the composer rather than being sent or reacted with.
    #[serde(default)]
    pub inserted: bool,
}

impl ExpressionPick {
    pub fn read(payload: &Value) -> Option<Self> {
        json::from_value(payload.clone()).ok().filter(|pick: &Self| !pick.kind.is_empty())
    }

    pub fn is_emoji(&self) -> bool {
        self.kind == "emoji"
    }

    pub fn is_sticker(&self) -> bool {
        self.kind == "sticker"
    }

    pub fn is_gif(&self) -> bool {
        self.kind == "gif"
    }

    /// A custom emoji's Discord id (`name:id`'s id); `None` for a Unicode one.
    pub fn emoji_id(&self) -> Option<&str> {
        self.is_emoji().then(|| self.id.rsplit_once(':').map(|(_, id)| id)).flatten().filter(|id| !id.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_write_only_what_was_set() {
        let options = PickerOptions::new()
            .gif_pick(Pick::Insert)
            .sticker_pick(Pick::Send)
            .hide_servers(["discord:1", " ", "discord:2"])
            .suggest(Suggest::Here)
            .gif_tab_favourites(true);
        let request = options.request();
        assert_eq!(request.method, "ui.picker_options");
        assert_eq!(
            request.payload,
            json!({ "gif_pick": "insert", "sticker_pick": "send", "hide_servers": ["discord:1", "discord:2"],
                    "suggest": "here", "gif_tab": "favourites" })
        );
        assert_eq!(PickerOptions::new().request().payload, json!({}));
        assert_eq!(Suggest::parse(" Unicode "), Some(Suggest::Unicode));
    }

    #[test]
    fn suggestions_drop_what_yapfast_refuses() {
        let request = suggestions([
            Suggestion::new(":shrug:", "¯\\_(ツ)_/¯").detail("shrug"),
            Suggestion::new("x", "too short a name"),
            Suggestion::new("nothing", ""),
            Suggestion::new("lenny face!", "( ͡° ͜ʖ ͡°)"),
        ]);
        assert_eq!(request.method, "ui.set_suggestions");
        let items = request.payload["items"].as_array().unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0], json!({ "name": "shrug", "insert": "¯\\_(ツ)_/¯", "detail": "shrug" }));
        assert_eq!(items[1]["name"], "lennyface");
        assert_eq!(Suggestion::new(&"a".repeat(40), "x").name.len(), 32);
    }

    #[test]
    fn a_pick_reads() {
        let pick = ExpressionPick::read(&json!({ "kind": "emoji", "id": "kekw:123", "name": "kekw", "inserted": true })).unwrap();
        assert!(pick.is_emoji() && pick.inserted);
        assert_eq!(pick.emoji_id(), Some("123"));
        let unicode = ExpressionPick::read(&json!({ "kind": "emoji", "id": "😀", "name": "grinning" })).unwrap();
        assert_eq!(unicode.emoji_id(), None);
        let gif = ExpressionPick::read(&json!({ "kind": "gif", "id": "9", "url": "https://t.co/g.gif" })).unwrap();
        assert!(gif.is_gif() && gif.url.is_some());
        assert_eq!(ExpressionPick::read(&json!({})), None);
    }
}
