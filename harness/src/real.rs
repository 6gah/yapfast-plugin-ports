//! The id and text shapes the real Yapfast host hands a plugin on Discord:
//! one id per kind on every surface (`docs/plugins/abi.md` "Ids" in the host
//! worktree `host-ids`, `cc0981abb`): a bare snowflake for a person and a
//! server, `discord:<guild>:<channel>` for a room, `d:<snowflake>` for a
//! message, `name:id` for a custom emoji.
//!
//! Build test data with these, and feed each path the shape it really carries:
//!
//! - live events (`message_create`, `message_update`, `message_delete`) and
//!   `messages.get`/`history`: [`message`] (every message has the same shape
//!   now). `body` is what the timeline shows (`@Name`, `:name:`), `body_raw`
//!   is Discord's text (`<@id>`, `<:name:id>`).
//! - a decorate request: [`decorate_request`], `author` the bare id,
//!   `author_name` the display name, `body_raw` Discord's text.
//!
//! ```ignore
//! use ports_harness::real::{self, Part::*};
//! let room = real::room(real::GUILD, real::CHANNEL);
//! let parts = [Text("hi "), User { id: real::BOB, name: "Bob" }];
//! let view = real::message(&room, real::MESSAGE, real::ALICE, "Alice", &parts);
//! fake.event("message_create", Some(&room), Some(real::ALICE), false, view);
//! fake.menu("quote", &real::menu_message(real::MESSAGE));
//! ```

use serde_json::{Value, json};

/// Realistic snowflakes, so a port that slices or parses ids meets real lengths.
pub const ME: &str = "1100000000000000001";
pub const ALICE: &str = "1206166457415639041";
pub const BOB: &str = "1206166457415639042";
pub const GUILD: &str = "1300000000000000001";
pub const CHANNEL: &str = "1300000000000000002";
pub const THREAD: &str = "1300000000000000003";
pub const DM_CHANNEL: &str = "1300000000000000004";
pub const ROLE: &str = "1300000000000000005";
pub const MESSAGE: &str = "1400000000000000001";
pub const EMOJI: &str = "1500000000000000001";
pub const STICKER: &str = "1500000000000000002";
/// When the messages these build were sent, in ms.
pub const AT: u64 = 1_767_225_600_000;

/// `account.me.id` and `account_ready.account`: the account's own snowflake,
/// the same id its messages' `author.id` carries.
pub const ACCOUNT_ID: &str = ME;

/// A person: the bare snowflake on every surface (timeline included).
pub fn person_id(snowflake: &str) -> String {
    snowflake.to_owned()
}

/// A channel or thread of a server: `discord:<guild>:<channel>`.
pub fn room(guild: &str, channel: &str) -> String {
    format!("discord:{guild}:{channel}")
}

/// A DM or a group DM: `discord:@me:<channel>`.
pub fn dm_room(channel: &str) -> String {
    format!("discord:@me:{channel}")
}

/// A server: the bare guild id on every surface (`server_join`, the server
/// menus, `servers.list`, `RoomView.server`, `profile_open`).
pub fn server_id(guild: &str) -> String {
    guild.to_owned()
}

/// A message as every payload names it: `d:<snowflake>`.
pub fn message_id(snowflake: &str) -> String {
    format!("d:{snowflake}")
}

/// The row id an older build gave a message this account sent this session:
/// `n:<nonce>`. The host sends `d:<id>` for it now; a call still takes this.
pub fn sent_row_id(nonce: &str) -> String {
    format!("n:{nonce}")
}

/// One piece of a message's text, so the same message can be written in each
/// shape the host hands out.
#[derive(Clone, Copy, Debug)]
pub enum Part<'a> {
    Text(&'a str),
    User { id: &'a str, name: &'a str },
    Role { id: &'a str, name: &'a str },
    Channel { id: &'a str, name: &'a str },
    Emoji { name: &'a str, id: &'a str, animated: bool },
    /// `<t:unix:style>`; `shown` is the date text the timeline renders it as.
    Time { unix: i64, style: &'a str, shown: &'a str },
}

/// Discord's own text: `<@id>`, `<@&role>`, `<#channel>`, `<:name:id>`,
/// `<a:name:id>`, `<t:unix:style>`. Live `body` and `body_raw` are this.
pub fn raw_text(parts: &[Part]) -> String {
    parts
        .iter()
        .map(|part| match *part {
            Part::Text(text) => text.to_owned(),
            Part::User { id, .. } => format!("<@{id}>"),
            Part::Role { id, .. } => format!("<@&{id}>"),
            Part::Channel { id, .. } => format!("<#{id}>"),
            Part::Emoji { name, id, animated } => format!("<{}:{name}:{id}>", if animated { "a" } else { "" }),
            Part::Time { unix, style, .. } => format!("<t:{unix}:{style}>"),
        })
        .collect()
}

/// What the timeline shows, which is the on-screen `body`, the decorate
/// request's `body` and (as typed) a pre_edit draft: `@Name`, `@Role`,
/// `#channel`, `:name:`, the date text.
pub fn shown_text(parts: &[Part]) -> String {
    parts
        .iter()
        .map(|part| match *part {
            Part::Text(text) => text.to_owned(),
            Part::User { name, .. } | Part::Role { name, .. } => format!("@{name}"),
            Part::Channel { name, .. } => format!("#{name}"),
            Part::Emoji { name, .. } => format!(":{name}:"),
            Part::Time { shown, .. } => shown.to_owned(),
        })
        .collect()
}

/// `body_raw` of a message read from the room on screen: Discord's text, but
/// a `<t:unix:style>` time is its date text (the timeline keeps no other).
pub fn timeline_raw_text(parts: &[Part]) -> String {
    parts
        .iter()
        .map(|part| match *part {
            Part::Time { .. } => shown_text(&[*part]),
            other => raw_text(&[other]),
        })
        .collect()
}

/// A MessageView as every surface carries it (`message_create`/`message_update`,
/// `messages.get`/`history`): id `d:<snowflake>`, author id the bare snowflake
/// with its avatar, `body` as the timeline shows it (`@Name`, `:name:`) and
/// `body_raw` as Discord holds it (`<@id>`, `<:name:id>`). The envelope
/// `author` of an event is the same bare snowflake.
pub fn message(room: &str, snowflake: &str, author: &str, author_name: &str, parts: &[Part]) -> Value {
    json!({
        "id": message_id(snowflake),
        "room": room,
        "author": {
            "id": author, "name": author_name, "own": author == ME, "bot": false,
            "avatar": format!("https://cdn.discordapp.com/avatars/{author}/a.webp"),
        },
        "body": shown_text(parts),
        "body_raw": raw_text(parts),
        "at": AT,
        "edited": false,
        "deleted": false,
        "attachments": [],
        "mentions_me": false,
        "pinned": false,
        "webhook": false,
    })
}

/// The same message as read from the room on screen: a `<t:…>` time in
/// `body_raw` is its date text. `row_id` is `d:<snowflake>`.
pub fn timeline_message(room: &str, row_id: &str, author: &str, author_name: &str, parts: &[Part]) -> Value {
    let mut view = message(room, row_id.strip_prefix("d:").unwrap_or(row_id), author, author_name, parts);
    view["id"] = json!(row_id);
    view["body_raw"] = json!(timeline_raw_text(parts));
    view
}

/// A decorate request: `author` the author's bare id, `author_name` the display
/// name, `body` what the timeline shows, `body_raw` Discord's text.
pub fn decorate_request(room: &str, snowflake: &str, author: &str, author_name: &str, parts: &[Part]) -> Value {
    json!({
        "room": room, "message": message_id(snowflake), "author": author, "author_name": author_name,
        "body": shown_text(parts), "body_raw": timeline_raw_text(parts), "own": author == ME,
        "pinned": false, "stickers": [],
    })
}

/// An attachment: id `d:<snowflake>:<index>` on every surface, as [`menu_image`].
pub fn live_attachment(message: &str, index: usize, name: &str, url: &str) -> Value {
    json!({ "id": format!("{}:{index}", message_id(message.strip_prefix("d:").unwrap_or(message))), "name": name, "bytes": 1024, "media": url })
}

/// `message_delete`'s payload: `{id: "d:<snowflake>", message?: <live view>}`.
pub fn message_delete(snowflake: &str, kept: Option<Value>) -> Value {
    match kept {
        Some(view) => json!({ "id": message_id(snowflake), "message": view }),
        None => json!({ "id": message_id(snowflake) }),
    }
}

/// `reaction_add`/`reaction_remove` payload for a custom emoji: `key` is
/// `:name:`, `emoji` the API form `name:id`, `person` bare. Envelope author is
/// `person` too.
pub fn reaction(message: &str, name: &str, emoji_id: &str, person: &str) -> Value {
    json!({ "message": message_id(message), "key": format!(":{name}:"), "emoji": format!("{name}:{emoji_id}"), "person": person })
}

/// The same for a unicode emoji: key and emoji are the character.
pub fn reaction_unicode(message: &str, emoji: &str, person: &str) -> Value {
    json!({ "message": message_id(message), "key": emoji, "emoji": emoji, "person": person })
}

/// A `message_pre_send` hook subject: the composer text as TYPED (`@Name`,
/// `:name:`), which the host wires to `<@id>`/`<:name:id>` after the hook.
/// `reply_to` is `d:<snowflake>`.
pub fn pre_send(room: &str, typed: &str, reply_to: Option<&str>) -> Value {
    let mut draft = json!({ "room": room, "body": typed, "attachments": [] });
    if let Some(reply) = reply_to {
        draft["reply_to"] = json!(message_id(reply));
        draft["reply_ping"] = json!(true);
    }
    json!({ "draft": draft })
}

/// A `message_pre_edit` hook subject: the timeline's text ([`shown_text`]).
pub fn pre_edit(room: &str, parts: &[Part]) -> Value {
    json!({ "draft": { "room": room, "body": shown_text(parts), "attachments": [] } })
}

/// A RoomView (`rooms.*`, `room_selected`): `server` is the BARE guild, null
/// for a DM.
pub fn room_view(room: &str, name: &str) -> Value {
    let rest = room.strip_prefix("discord:").unwrap_or(room);
    let guild = rest.split_once(':').map(|(guild, _)| guild).filter(|guild| *guild != "@me");
    json!({ "id": room, "name": name, "network": "discord", "server": guild, "dm": guild.is_none(), "nsfw": false, "voice": [] })
}

/// `server_join`/`server_remove` payload: `server` the bare guild.
pub fn server_join(guild: &str, name: &str) -> Value {
    json!({ "server": server_id(guild), "name": name })
}

/// `profile_open` payload: person bare, server bare or null.
pub fn profile_open(person: &str, guild: Option<&str>) -> Value {
    json!({ "person": person, "server": guild, "large": false, "beside_dm": false })
}

/// Menu target of a message (`message` menu, `message.actions`,
/// `message.under`, `menu.message` slots): `d:<snowflake>`.
pub fn menu_message(snowflake: &str) -> String {
    message_id(snowflake)
}

/// Menu target of a person (`user`, `user_profile`, `menu.user`, profile and
/// member badge slots): the BARE snowflake.
pub fn menu_person(snowflake: &str) -> String {
    snowflake.to_owned()
}

/// Menu target of a server (`server`, `server_header`): the bare guild.
pub fn menu_server(guild: &str) -> String {
    server_id(guild)
}

/// Menu target of a role: `<guild>:<role>` while a server room is open,
/// else the bare role.
pub fn menu_role(guild: Option<&str>, role: &str) -> String {
    match guild {
        Some(guild) => format!("{guild}:{role}"),
        None => role.to_owned(),
    }
}

/// Menu target of an emoji (`emoji`): `name:id` for a custom emoji, else the
/// character. A custom emoji's menu input also carries `emoji` ([`menu_emoji_input`]).
pub fn menu_emoji(name_or_char: &str, id: Option<&str>) -> String {
    match id {
        Some(id) => format!("{name_or_char}:{id}"),
        None => name_or_char.to_owned(),
    }
}

/// The `emoji` object a custom emoji's menu input carries beside its target.
pub fn menu_emoji_input(name: &str, id: &str, animated: bool) -> Value {
    json!({
        "key": format!("{name}:{id}"), "id": id, "name": name, "animated": animated,
        "url": format!("https://cdn.discordapp.com/emojis/{id}.{}", if animated { "gif" } else { "png" }),
    })
}

/// Menu target of a picture (`image`): `<row id>:<index>`, e.g. `d:<snowflake>:0`.
pub fn menu_image(row_id: &str, index: usize) -> String {
    format!("{row_id}:{index}")
}

#[cfg(test)]
mod tests {
    use super::Part::*;
    use super::*;

    const PARTS: [Part<'static>; 6] = [
        Text("hi "),
        User { id: BOB, name: "Bob" },
        Text(" in "),
        Channel { id: CHANNEL, name: "general" },
        Emoji { name: "wave", id: EMOJI, animated: false },
        Time { unix: 1_767_225_600, style: "R", shown: "1 Jan 2026" },
    ];

    #[test]
    fn each_path_writes_the_message_its_own_way() {
        let room = room(GUILD, CHANNEL);
        let live = message(&room, MESSAGE, ALICE, "Alice", &PARTS);
        assert_eq!(live["id"], "d:1400000000000000001");
        assert_eq!(live["author"]["id"], ALICE);
        assert_eq!(live["body"], "hi @Bob in #general:wave:1 Jan 2026");
        assert_eq!(live["body_raw"], format!("hi <@{BOB}> in <#{CHANNEL}><:wave:{EMOJI}><t:1767225600:R>"));

        let shown = timeline_message(&room, &message_id(MESSAGE), ALICE, "Alice", &PARTS);
        assert_eq!(shown["author"]["id"], ALICE);
        assert_eq!(shown["body"], "hi @Bob in #general:wave:1 Jan 2026");
        assert_eq!(shown["body_raw"], format!("hi <@{BOB}> in <#{CHANNEL}><:wave:{EMOJI}>1 Jan 2026"));

        let request = decorate_request(&room, MESSAGE, ALICE, "Alice", &PARTS);
        assert_eq!((request["author"].as_str(), request["author_name"].as_str()), (Some(ALICE), Some("Alice")));
    }

    #[test]
    fn ids_and_targets() {
        assert_eq!(dm_room(DM_CHANNEL), "discord:@me:1300000000000000004");
        assert_eq!(room_view(&dm_room(DM_CHANNEL), "Bob")["server"], Value::Null);
        assert_eq!(room_view(&room(GUILD, THREAD), "t")["server"], GUILD);
        assert_eq!(menu_server(GUILD), GUILD);
        assert_eq!(menu_role(Some(GUILD), ROLE), format!("{GUILD}:{ROLE}"));
        assert_eq!(menu_image(&message_id(MESSAGE), 0), "d:1400000000000000001:0");
        assert_eq!(reaction(MESSAGE, "wave", EMOJI, BOB)["emoji"], format!("wave:{EMOJI}"));
    }
}
