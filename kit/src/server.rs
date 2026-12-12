//! A server's details, channels and invites (host-apis-b). Everything here is
//! answered later: make it with [`Request::ask`] and read the answer with
//! the matching `*_answer`.
//!
//! ```ignore
//! Request::new(method::SERVERS_DETAILS, json!({ "server": id })).ask(&mut host, "about"); // servers.read
//! let about = kit::server::about_answer(&reply);          // owner, created_ms, member_count, boosts, ...
//! kit::server::overwrites(room).ask(&mut host, "who");    // servers.read
//! kit::server::hidden_rooms(server).ask(&mut host, "hidden");
//! NewChannel::new(server, "general").kind(ChannelKind::Voice).parent(cat).request().ask(&mut host, "made"); // servers.manage + a click
//! kit::server::create_invite(room, 0, 0, false).ask(&mut host, "invite");   // servers.manage + a click
//! kit::server::invite("discord.gg/abc").ask(&mut host, "lookup");          // servers.read
//! ```

use serde::{Deserialize, Serialize};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::wire::method;

use crate::request::{Request, answer};

/// `servers.details`'s request.
pub fn details(server: &str) -> Request {
    Request::new(method::SERVERS_DETAILS, json!({ "server": server }))
}

/// What host-apis-b added to `servers.details` (roles, emojis and stickers are
/// still read as before: `kit::roles`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct ServerAbout {
    /// The owner's id.
    #[serde(default)]
    pub owner: Option<String>,
    /// When the server began, from its id (Unix milliseconds).
    #[serde(default)]
    pub created_ms: u64,
    /// When this account joined.
    #[serde(default)]
    pub joined_ms: Option<u64>,
    /// What Discord last said; how many are online isn't sent.
    #[serde(default)]
    pub member_count: Option<u64>,
    #[serde(default)]
    pub banner: Option<String>,
    #[serde(default)]
    pub boosts: u32,
    #[serde(default)]
    pub boost_tier: u8,
    #[serde(default)]
    pub verified: bool,
    #[serde(default)]
    pub community: bool,
    #[serde(default)]
    pub invites_disabled: bool,
    #[serde(default)]
    pub invites_paused_until: Option<u64>,
    #[serde(default)]
    pub age_restricted: bool,
    #[serde(default)]
    pub mfa: bool,
    #[serde(default)]
    pub text_channels: u32,
    #[serde(default)]
    pub voice_channels: u32,
    #[serde(default)]
    pub categories: u32,
    #[serde(default)]
    pub role_count: u32,
    #[serde(default)]
    pub rules_channel: Option<String>,
    #[serde(default)]
    pub afk_channel: Option<String>,
    /// The account's permissions there, Discord's bit field as a decimal string.
    #[serde(default)]
    pub permissions: String,
}

impl ServerAbout {
    pub fn is_owner(&self, person: &str) -> bool {
        self.owner.as_deref() == Some(person)
    }
}

pub fn about_answer(answer_: &HostReturn) -> Option<ServerAbout> {
    answer(answer_)
}

/// One permission overwrite: `kind` `role` (the server's own id is @everyone)
/// or `member`, bits as decimal strings.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct Overwrite {
    pub id: String,
    pub kind: String,
    #[serde(default)]
    pub allow: String,
    #[serde(default)]
    pub deny: String,
}

impl Overwrite {
    pub fn allow_bits(&self) -> u64 {
        self.allow.parse().unwrap_or(0)
    }

    pub fn deny_bits(&self) -> u64 {
        self.deny.parse().unwrap_or(0)
    }

    pub fn is_role(&self) -> bool {
        self.kind == "role"
    }
}

/// `rooms.overwrites`'s answer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct RoomAccess {
    #[serde(default)]
    pub overwrites: Vec<Overwrite>,
    /// What the account may do there.
    #[serde(default)]
    pub permissions: String,
    /// The account can't see it.
    #[serde(default)]
    pub hidden: bool,
}

/// `rooms.overwrites`: a server channel's or category's overwrites (`servers.read`).
pub fn overwrites(room: &str) -> Request {
    Request::new(method::ROOMS_OVERWRITES, json!({ "room": room }))
}

pub fn overwrites_answer(answer_: &HostReturn) -> Option<RoomAccess> {
    answer(answer_)
}

/// A channel the account can't see.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct HiddenRoom {
    pub room: String,
    /// Discord sends some with no name.
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub parent: Option<String>,
    #[serde(default)]
    pub position: i64,
    #[serde(default)]
    pub voice: bool,
}

/// `rooms.hidden`: the server's channels the account can't see (`servers.read`).
pub fn hidden_rooms(server: &str) -> Request {
    Request::new(method::ROOMS_HIDDEN, json!({ "server": server }))
}

pub fn hidden_answer(answer_: &HostReturn) -> Option<Vec<HiddenRoom>> {
    answer(answer_)
}

/// A channel's kind, as Create Channel offers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChannelKind {
    #[default]
    Text,
    Voice,
    Category,
    Announcement,
    Stage,
    Forum,
}

impl ChannelKind {
    pub fn name(self) -> &'static str {
        match self {
            ChannelKind::Text => "text",
            ChannelKind::Voice => "voice",
            ChannelKind::Category => "category",
            ChannelKind::Announcement => "announcement",
            ChannelKind::Stage => "stage",
            ChannelKind::Forum => "forum",
        }
    }
}

/// `channels.create`, built (`servers.manage` and a click; answered `{ room }`).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct NewChannel {
    server: String,
    name: String,
    kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    parent: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    topic: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    overwrites: Vec<Overwrite>,
}

impl NewChannel {
    pub fn new(server: &str, name: &str) -> Self {
        NewChannel {
            server: server.into(),
            name: name.trim().chars().take(100).collect(),
            kind: ChannelKind::Text.name(),
            parent: None,
            topic: None,
            overwrites: vec![],
        }
    }

    pub fn kind(mut self, kind: ChannelKind) -> Self {
        self.kind = kind.name();
        self
    }

    /// In this category.
    pub fn parent(mut self, category: &str) -> Self {
        self.parent = (!category.is_empty()).then(|| category.to_owned());
        self
    }

    pub fn topic(mut self, topic: &str) -> Self {
        self.topic = (!topic.is_empty()).then(|| topic.chars().take(1024).collect());
        self
    }

    /// As `rooms.overwrites` gave them (a category's, copied, say).
    pub fn overwrites(mut self, overwrites: Vec<Overwrite>) -> Self {
        self.overwrites = overwrites;
        self
    }

    pub fn request(&self) -> Request {
        Request::new(method::CHANNELS_CREATE, self)
    }
}

/// The room `channels.create` made.
pub fn created_room(answer_: &HostReturn) -> Option<String> {
    match answer_ {
        HostReturn::Ok(value) => value["room"].as_str().map(str::to_owned),
        _ => None,
    }
}

/// `channels.delete`: a channel or a category (`servers.manage` and a click).
pub fn delete_channel(room: &str) -> Request {
    Request::new(method::CHANNELS_DELETE, json!({ "room": room }))
}

/// `invites.create`: `max_age` seconds (0 for ever; Discord's own default is a
/// week, 604800), `max_uses` (0 for any), `temporary` membership
/// (`servers.manage` and a click).
pub fn create_invite(room: &str, max_age: u32, max_uses: u32, temporary: bool) -> Request {
    Request::new(
        method::INVITES_CREATE,
        json!({ "room": room, "max_age": max_age, "max_uses": max_uses, "temporary": temporary }),
    )
}

/// What `invites.create` made.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct NewInvite {
    pub code: String,
    #[serde(default)]
    pub url: String,
}

pub fn new_invite_answer(answer_: &HostReturn) -> Option<NewInvite> {
    answer(answer_)
}

/// An invite's code from a code or a `discord.gg/…` / `discord.com/invite/…` link.
pub fn invite_code(text: &str) -> String {
    let text = text.trim().trim_end_matches('/');
    let text = text.split(['?', '#']).next().unwrap_or_default();
    text.rsplit('/').next().unwrap_or_default().to_owned()
}

/// `invites.get`: what an invite leads to (`servers.read`).
pub fn invite(code_or_link: &str) -> Request {
    Request::new(method::INVITES_GET, json!({ "code": invite_code(code_or_link) }))
}

/// `invites.get`'s answer.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct InviteInfo {
    pub code: String,
    #[serde(default)]
    pub server: Option<String>,
    #[serde(default)]
    pub server_name: String,
    #[serde(default)]
    pub features: Vec<String>,
    #[serde(default)]
    pub channel: Option<String>,
    #[serde(default)]
    pub channel_name: String,
    #[serde(default)]
    pub inviter: Option<String>,
    #[serde(default)]
    pub inviter_name: String,
    #[serde(default)]
    pub expires_at: Value,
    #[serde(default)]
    pub members: Option<u64>,
    #[serde(default)]
    pub online: Option<u64>,
}

pub fn invite_answer(answer_: &HostReturn) -> Option<InviteInfo> {
    answer(answer_)
}

/// `servers.set_invites_disabled`: pauses the server's invites with no end, or
/// lets them in again (`servers.manage` and a click).
pub fn set_invites_disabled(server: &str, disabled: bool) -> Request {
    Request::new(method::SERVERS_SET_INVITES_DISABLED, json!({ "server": server, "disabled": disabled }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn about_reads_the_new_fields() {
        let about = about_answer(&HostReturn::Ok(json!({
            "roles": [], "emojis": [], "stickers": [], "permissions": "8", "owner": "4",
            "created_ms": 1_420_070_400_000u64, "member_count": 12, "boosts": 3, "boost_tier": 1,
            "verified": false, "community": true, "invites_disabled": false, "age_restricted": false,
            "mfa": false, "text_channels": 5, "voice_channels": 2, "categories": 1, "role_count": 4 })))
        .unwrap();
        assert!(about.is_owner("4") && about.community);
        assert_eq!((about.member_count, about.boosts, about.text_channels), (Some(12), 3, 5));
        assert_eq!(details("discord:1").payload, json!({ "server": "discord:1" }));
        // An older host's answer, without them, still reads.
        assert_eq!(about_answer(&HostReturn::Ok(json!({ "roles": [] }))).unwrap().owner, None);
    }

    #[test]
    fn access_and_hidden_rooms() {
        let access = overwrites_answer(&HostReturn::Ok(json!({
            "overwrites": [{ "id": "1", "kind": "role", "allow": "1024", "deny": "0" }], "permissions": "1024", "hidden": false })))
        .unwrap();
        assert!(access.overwrites[0].is_role());
        assert_eq!(access.overwrites[0].allow_bits(), 1024);
        let hidden = hidden_answer(&HostReturn::Ok(json!([{ "room": "discord:1:9", "name": "", "kind": "text", "position": 3, "voice": false }]))).unwrap();
        assert_eq!(hidden[0].room, "discord:1:9");
        assert_eq!(overwrites("discord:1:2").method, "rooms.overwrites");
        assert_eq!(hidden_rooms("discord:1").payload, json!({ "server": "discord:1" }));
    }

    #[test]
    fn channels_and_invites() {
        let made = NewChannel::new("discord:1", " lobby ").kind(ChannelKind::Voice).parent("discord:1:5").request();
        assert_eq!(made.method, "channels.create");
        assert_eq!(made.payload, json!({ "server": "discord:1", "name": "lobby", "kind": "voice", "parent": "discord:1:5" }));
        assert_eq!(created_room(&HostReturn::Ok(json!({ "room": "discord:1:7" }))).as_deref(), Some("discord:1:7"));
        assert_eq!(delete_channel("discord:1:7").payload, json!({ "room": "discord:1:7" }));
        assert_eq!(create_invite("discord:1:2", 0, 5, true).payload, json!({ "room": "discord:1:2", "max_age": 0, "max_uses": 5, "temporary": true }));
        assert_eq!(invite_code("https://discord.gg/abc?x=1"), "abc");
        assert_eq!(invite_code("discord.com/invite/xyz/"), "xyz");
        assert_eq!(invite(" abc ").payload, json!({ "code": "abc" }));
        let info = invite_answer(&HostReturn::Ok(json!({ "code": "abc", "server_name": "S", "features": ["COMMUNITY"], "members": 10 }))).unwrap();
        assert_eq!(info.members, Some(10));
        assert_eq!(set_invites_disabled("discord:1", true).method, "servers.set_invites_disabled");
    }
}
