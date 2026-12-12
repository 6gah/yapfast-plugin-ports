//! A message's embeds, clicks, pins, spoilers and who reacted (host-apis-b).
//!
//! ```ignore
//! kit::message::suppress_embeds(room, message, true).ask(&mut host, "suppress");  // messages.send + a click
//! kit::message::unfurl(&["https://youtu.be/x"]).ask(&mut host, "unfurl");          // messages.read
//! Decoration { hide_embeds: true, ..Decoration::default() }                          // messages.filter, this person only
//! if let Some(click) = MessageClick::read(&event.payload) { if click.double() && click.own { .. } }
//! kit::message::pin(room, message, true).ask(&mut host, "pin");                    // messages.send + a click
//! kit::message::reveal_spoilers(room, None).post();                                // no capability
//! kit::message::reaction_users(room, message, "🔥").after(last).ask(&mut host, "who"); // messages.read
//! ```

use serde::{Deserialize, Serialize};
use yapfast_pdk::json::{self, Value, json};
use yapfast_pdk::wire::method;

use crate::request::Request;

/// One embed of a message (a message payload's `embeds`, or one
/// `discord.unfurl` made).
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct Embed {
    /// `rich`, `link`, `video`, `image`, ... (unfurl answers name it).
    #[serde(default, rename = "type", skip_serializing_if = "String::is_empty")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub url: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Discord gives these as strings or `{ name, url }`; kept as they came.
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub provider: Value,
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub author: Value,
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub footer: Value,
    /// `#rrggbb`, or Discord's number.
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub colour: Value,
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub video: Value,
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub image: Value,
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub thumbnail: Value,
}

/// Words of a field given as a string or as `{ name }` / `{ text }`.
pub fn words_of(field: &Value) -> String {
    match field {
        Value::String(words) => words.clone(),
        Value::Object(object) => object
            .get("name")
            .or_else(|| object.get("text"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        _ => String::new(),
    }
}

impl Embed {
    pub fn provider_name(&self) -> String {
        words_of(&self.provider)
    }

    pub fn author_name(&self) -> String {
        words_of(&self.author)
    }

    /// Its colour as `#rrggbb`, from a code or Discord's number.
    pub fn colour_code(&self) -> Option<String> {
        match &self.colour {
            Value::String(code) => crate::own_colour(code),
            Value::Number(number) => number.as_u64().filter(|n| *n <= 0xff_ffff).map(|n| format!("#{n:06x}")),
            _ => None,
        }
    }
}

/// A message's embeds, from an event payload (`embeds`).
pub fn embeds_of(payload: &Value) -> Vec<Embed> {
    payload["embeds"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|embed| json::from_value(embed.clone()).ok())
        .collect()
}

/// Discord's message flag: its embeds are suppressed.
pub const FLAG_SUPPRESS_EMBEDS: u64 = 4;
/// Discord's message flag: sent silently.
pub const FLAG_SILENT: u64 = 4096;

/// A message payload's `flags`.
pub fn flags_of(payload: &Value) -> u64 {
    payload["flags"].as_u64().unwrap_or(0)
}

/// `messages.suppress_embeds`: hides a message's embeds for everyone
/// (`suppress`) or shows them again. Answered later with `true`; needs
/// `messages.send` and a click; Discord allows it on the person's own message
/// or where they may manage messages.
pub fn suppress_embeds(room: &str, message: &str, suppress: bool) -> Request {
    Request::new(method::MESSAGES_SUPPRESS_EMBEDS, json!({ "room": room, "message": message, "suppress": suppress }))
}

/// The most links one `discord.unfurl` takes.
pub const UNFURL_URLS: usize = 10;

/// `discord.unfurl`: the embeds Discord makes for up to ten web links (others
/// and those past ten are left out). Answered later; read with
/// [`unfurl_answer`]. Needs `messages.read`.
pub fn unfurl<S: AsRef<str>>(urls: impl IntoIterator<Item = S>) -> Request {
    let urls: Vec<String> = urls
        .into_iter()
        .map(|url| url.as_ref().trim().to_owned())
        .filter(|url| (url.starts_with("https://") || url.starts_with("http://")) && url.len() <= 2048)
        .take(UNFURL_URLS)
        .collect();
    Request::new(method::DISCORD_UNFURL, json!({ "urls": urls }))
}

/// One link's embeds, as `discord.unfurl` answers.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Unfurled {
    pub url: String,
    #[serde(default)]
    pub embeds: Vec<Embed>,
}

/// `discord.unfurl`'s answer: each link's embeds, and `other` for a link
/// Discord rewrote.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct UnfurlAnswer {
    #[serde(default)]
    pub links: Vec<Unfurled>,
    #[serde(default)]
    pub other: Vec<Embed>,
}

pub fn unfurl_answer(answer: &yapfast_pdk::call::HostReturn) -> Option<UnfurlAnswer> {
    crate::request::answer(answer)
}

/// A click on a message's row (`message_click`, with `messages.read`): a
/// gesture, so a double-click may start an edit or a reply.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct MessageClick {
    pub message: String,
    /// 1, or 2 for a double-click.
    #[serde(default = "one")]
    pub clicks: u8,
    #[serde(default)]
    pub own: bool,
    #[serde(default)]
    pub ctrl: bool,
    #[serde(default)]
    pub shift: bool,
    #[serde(default)]
    pub alt: bool,
    #[serde(default)]
    pub meta: bool,
}

fn one() -> u8 {
    1
}

impl MessageClick {
    pub fn read(payload: &Value) -> Option<Self> {
        json::from_value(payload.clone()).ok().filter(|click: &Self| !click.message.is_empty())
    }

    pub fn double(&self) -> bool {
        self.clicks >= 2
    }

    /// No key held.
    pub fn plain(&self) -> bool {
        !(self.ctrl || self.shift || self.alt || self.meta)
    }
}

/// `messages.pin`: pins a message (`pinned`) or unpins it. Answered later
/// with `true`; needs `messages.send` and a click.
pub fn pin(room: &str, message: &str, pinned: bool) -> Request {
    Request::new(method::MESSAGES_PIN, json!({ "room": room, "message": message, "pinned": pinned }))
}

/// `messages.reveal_spoilers`: one message's spoilers shown, or every one of
/// the room on screen with `None`. Answered at once; no capability.
pub fn reveal_spoilers(room: &str, message: Option<&str>) -> Request {
    let mut payload = json!({ "room": room });
    if let Some(message) = message {
        payload["message"] = json!(message);
    }
    Request::new(method::MESSAGES_REVEAL_SPOILERS, payload)
}

/// `discord.reaction_users`, built: who reacted to a message with one emoji.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ReactionUsers {
    room: String,
    message: String,
    emoji: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    burst: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    after: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    limit: Option<u32>,
}

/// `emoji` as Discord writes it: the emoji, or `name:id`.
pub fn reaction_users(room: &str, message: &str, emoji: &str) -> ReactionUsers {
    ReactionUsers { room: room.into(), message: message.into(), emoji: emoji.into(), burst: false, after: None, limit: None }
}

impl ReactionUsers {
    /// Super reactions.
    pub fn burst(mut self, burst: bool) -> Self {
        self.burst = burst;
        self
    }

    /// The page after this user's id.
    pub fn after(mut self, person: &str) -> Self {
        self.after = (!person.is_empty()).then(|| person.to_owned());
        self
    }

    /// 1 to 100 a page.
    pub fn limit(mut self, most: u32) -> Self {
        self.limit = Some(most.clamp(1, 100));
        self
    }

    /// Answered later; read with [`reactors_answer`]. Needs `messages.read`.
    pub fn request(&self) -> Request {
        Request::new(method::DISCORD_REACTION_USERS, self)
    }

    pub fn ask(&self, host: &mut crate::Host, tag: &str) -> Option<yapfast_pdk::call::HostReturn> {
        self.request().ask(host, tag)
    }
}

/// One person who reacted.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Reactor {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub avatar: String,
}

pub fn reactors_answer(answer: &yapfast_pdk::call::HostReturn) -> Option<Vec<Reactor>> {
    crate::request::answer(answer)
}

/// A `reaction_add` / `reaction_remove` payload: `{ message, key, emoji,
/// person }`, `person` who reacted or took theirs back.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Reaction {
    pub message: String,
    /// The emoji as Discord writes it in a reaction (`name:id` for a custom one).
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub emoji: String,
    #[serde(default)]
    pub person: String,
}

impl Reaction {
    pub fn read(payload: &Value) -> Option<Self> {
        json::from_value(payload.clone()).ok().filter(|reaction: &Self| !reaction.message.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use yapfast_pdk::call::HostReturn;

    #[test]
    fn embed_calls_write_their_payloads() {
        assert_eq!(
            suppress_embeds("discord:1:2", "d:3", true).payload,
            json!({ "room": "discord:1:2", "message": "d:3", "suppress": true })
        );
        let many: Vec<String> = (0..12).map(|n| format!("https://a.test/{n}")).collect();
        let request = unfurl(many.iter().map(String::as_str).chain(["ftp://no"]));
        assert_eq!(request.method, "discord.unfurl");
        assert_eq!(request.payload["urls"].as_array().unwrap().len(), 10);
        let answer = HostReturn::Ok(json!({ "links": [{ "url": "https://a.test/0", "embeds": [{ "type": "link", "title": "A", "provider": { "name": "YouTube" }, "colour": 16711680 }] }], "other": [] }));
        let read = unfurl_answer(&answer).unwrap();
        assert_eq!(read.links[0].embeds[0].title, "A");
        assert_eq!(read.links[0].embeds[0].provider_name(), "YouTube");
        assert_eq!(read.links[0].embeds[0].colour_code().as_deref(), Some("#ff0000"));
    }

    #[test]
    fn a_message_payload_says_its_embeds_and_flags() {
        let payload = json!({ "flags": 4100, "embeds": [{ "url": "https://x", "title": "T", "footer": "f", "colour": "#00FF00" }] });
        let embeds = embeds_of(&payload);
        assert_eq!(embeds.len(), 1);
        assert_eq!(words_of(&embeds[0].footer), "f");
        assert_eq!(embeds[0].colour_code().as_deref(), Some("#00ff00"));
        assert!(flags_of(&payload) & FLAG_SUPPRESS_EMBEDS != 0 && flags_of(&payload) & FLAG_SILENT != 0);
        assert!(embeds_of(&json!({})).is_empty());
    }

    #[test]
    fn clicks_pins_and_spoilers() {
        let click = MessageClick::read(&json!({ "message": "d:1", "clicks": 2, "own": true, "shift": true })).unwrap();
        assert!(click.double() && click.own && !click.plain());
        assert!(MessageClick::read(&json!({ "message": "d:1" })).unwrap().plain());
        assert_eq!(pin("r", "m", false).payload, json!({ "room": "r", "message": "m", "pinned": false }));
        assert_eq!(reveal_spoilers("r", None).payload, json!({ "room": "r" }));
        assert_eq!(reveal_spoilers("r", Some("m")).payload, json!({ "room": "r", "message": "m" }));
    }

    #[test]
    fn who_reacted() {
        let request = reaction_users("r", "m", "kekw:1").burst(true).after("9").limit(500).request();
        assert_eq!(request.method, "discord.reaction_users");
        assert_eq!(request.payload, json!({ "room": "r", "message": "m", "emoji": "kekw:1", "burst": true, "after": "9", "limit": 100 }));
        assert_eq!(reaction_users("r", "m", "🔥").request().payload, json!({ "room": "r", "message": "m", "emoji": "🔥" }));
        let people = reactors_answer(&HostReturn::Ok(json!([{ "id": "1", "name": "Ann", "username": "ann", "avatar": "" }]))).unwrap();
        assert_eq!(people[0].name, "Ann");
        let reaction = Reaction::read(&json!({ "message": "d:1", "key": "🔥", "emoji": "🔥", "person": "4" })).unwrap();
        assert_eq!(reaction.person, "4");
    }
}
