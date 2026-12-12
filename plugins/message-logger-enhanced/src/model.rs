//! What the logger remembers: the messages it saw (`Said`), and the log's
//! records (`Rec`), one per logged message as MessageLoggerEnhanced keeps one
//! (`DBMessageRecord`): its status, and the message with its edit history.
//! The export file is Equicord's own (`{ "messages": [ { message_id,
//! channel_id, status, message } ] }`), so a log moves between the two.

use serde::{Deserialize, Serialize};
use yapfast_pdk::json::{Value, json};

use crate::time;

/// Which tab a record belongs on, as `DBMessageStatus` names them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Status {
    #[serde(rename = "DELETED")]
    #[default]
    Deleted,
    #[serde(rename = "EDITED")]
    Edited,
    #[serde(rename = "GHOST_PINGED")]
    Ghost,
}

impl Status {
    /// The tab's words: Deleted, Edited, Ghost Pinged.
    pub fn tab(self) -> &'static str {
        match self {
            Status::Deleted => "Deleted",
            Status::Edited => "Edited",
            Status::Ghost => "Ghost Pinged",
        }
    }

    pub fn of_tab(tab: &str) -> Status {
        match tab {
            "Edited" => Status::Edited,
            "Ghost Pinged" => Status::Ghost,
            _ => Status::Deleted,
        }
    }
}

/// A file a message carried.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileRef {
    pub name: String,
    #[serde(default)]
    pub bytes: u64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub content_type: String,
    /// What `media.get` reads it by: only while the message is in memory.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub media: String,
    /// The storage key of the copy kept of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept: Option<String>,
}

impl FileRef {
    /// Whether it is a picture, by its type or its name.
    pub fn is_image(&self) -> bool {
        self.content_type.starts_with("image") || has_extension(&self.name, &["png", "jpg", "jpeg", "gif", "webp", "bmp", "avif"])
    }

    pub fn is_video(&self) -> bool {
        self.content_type.starts_with("video") || has_extension(&self.name, &["mp4", "webm", "mov", "mkv"])
    }
}

fn has_extension(name: &str, wanted: &[&str]) -> bool {
    name.rsplit_once('.').is_some_and(|(_, ext)| wanted.contains(&ext.to_lowercase().as_str()))
}

/// A message as the logger saw it arrive: what an edit is compared with and
/// a deletion is logged from.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Said {
    pub room: String,
    pub author: String,
    /// The name shown: display name, else username.
    pub name: String,
    pub username: String,
    pub avatar: String,
    pub body: String,
    pub at: u64,
    pub bot: bool,
    pub webhook: bool,
    pub own: bool,
    pub mentions_me: bool,
    pub files: Vec<FileRef>,
    /// Remembered by Enhanced's own cache (a DM, a whitelisted id, or Cache
    /// Messages From Servers), as `isCachedByUs` says.
    #[serde(skip)]
    pub strict: bool,
}

/// Discord's raw text (`<@id>`, `<:name:id>`, `<t:..>`: what a live message holds) as words a
/// person reads, for every place the log shows a message's text.
pub fn plain_words(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('<') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let Some(close) = after.find('>').filter(|close| *close <= 64) else {
            out.push('<');
            rest = after;
            continue;
        };
        let inside = &after[..close];
        let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        let replaced = if inside.strip_prefix("@&").is_some_and(digits) {
            Some("@role".to_owned())
        } else if inside.strip_prefix('@').map(|id| id.strip_prefix('!').unwrap_or(id)).is_some_and(digits) {
            Some("@user".to_owned())
        } else if inside.strip_prefix('#').is_some_and(digits) {
            Some("#channel".to_owned())
        } else if let Some(emoji) = inside.strip_prefix("a:").or_else(|| inside.strip_prefix(':')) {
            emoji.split_once(':').filter(|(name, id)| !name.is_empty() && digits(id)).map(|(name, _)| format!(":{name}:"))
        } else if inside.strip_prefix("t:").and_then(|s| s.split(':').next()).is_some_and(digits) {
            Some("a time".to_owned())
        } else {
            None
        };
        match replaced {
            Some(words) => out.push_str(&words),
            None => {
                out.push('<');
                out.push_str(inside);
                out.push('>');
            }
        }
        rest = &after[close + 1..];
    }
    out.push_str(rest);
    out
}

impl Said {
    pub fn of(message: &yapfast_pdk::event::MessageView) -> Said {
        let author = &message.author;
        Said {
            room: message.room.clone(),
            author: author.id.clone(),
            name: author.display_name.clone().filter(|name| !name.is_empty()).unwrap_or_else(|| author.name.clone()),
            username: author.name.clone(),
            avatar: author.avatar.clone().filter(|avatar| avatar.starts_with("https://")).unwrap_or_default(),
            // Discord's text, the same in a live event and in the history: `body` reads names.
            body: if message.body_raw.is_empty() { message.body.clone() } else { message.body_raw.clone() },
            at: message.at,
            bot: author.bot,
            webhook: message.webhook,
            own: author.own,
            mentions_me: message.mentions_me,
            files: message
                .attachments
                .iter()
                .map(|file| FileRef {
                    name: file.name.clone(),
                    bytes: file.bytes,
                    content_type: file.content_type.clone().unwrap_or_default(),
                    media: file.media.clone(),
                    kept: None,
                })
                .collect(),
            strict: false,
        }
    }
}

/// One earlier version of an edited message.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Edit {
    /// When it was replaced.
    pub at: u64,
    pub body: String,
}

/// One log record.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Rec {
    pub id: String,
    pub room: String,
    pub status: Status,
    pub author: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub username: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub avatar: String,
    /// What it said last.
    pub body: String,
    /// When it was written.
    pub at: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edits: Vec<Edit>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub deleted_at: u64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bot: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub webhook: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mentions_me: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<FileRef>,
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

impl Rec {
    /// A record of `said` with `status`.
    pub fn of(id: &str, said: &Said, status: Status) -> Rec {
        Rec {
            id: id.to_owned(),
            room: said.room.clone(),
            status,
            author: said.author.clone(),
            name: said.name.clone(),
            username: said.username.clone(),
            avatar: said.avatar.clone(),
            body: said.body.clone(),
            at: said.at,
            edits: Vec::new(),
            deleted_at: 0,
            bot: said.bot,
            webhook: said.webhook,
            mentions_me: said.mentions_me,
            files: said.files.iter().map(|file| FileRef { media: String::new(), ..file.clone() }).collect(),
        }
    }

    /// The channel and server it was in: a room is `discord:<server>:<channel>`.
    pub fn channel(&self) -> &str {
        kit::text::room_parts(&self.room).map_or(self.room.as_str(), |(_, channel)| channel)
    }

    pub fn server(&self) -> Option<&str> {
        kit::text::room_parts(&self.room).map(|(server, _)| server).filter(|server| *server != "@me")
    }
}

/// A message's id without Yapfast's `d:` marker, as Discord writes it.
pub fn bare_id(id: &str) -> &str {
    id.strip_prefix("d:").unwrap_or(id)
}

/// Discord's avatar hash of a CDN avatar address, if it is one.
fn avatar_hash(url: &str) -> Option<&str> {
    let tail = url.strip_prefix("https://cdn.discordapp.com/avatars/")?;
    let (_, file) = tail.split_once('/')?;
    file.split(['.', '?']).next().filter(|hash| !hash.is_empty())
}

/// Equicord's record for `rec`: what its Export logs writes, so its Import logs
/// reads this plugin's file.
pub fn to_equicord(rec: &Rec) -> Value {
    let id = bare_id(&rec.id);
    let channel = rec.channel();
    let attachments: Vec<Value> = rec
        .files
        .iter()
        .enumerate()
        .map(|(n, file)| {
            let mut value = json!({ "id": format!("{id}{n}"), "filename": file.name, "size": file.bytes });
            if !file.content_type.is_empty() {
                value["content_type"] = json!(file.content_type);
            }
            value
        })
        .collect();
    let mut author = json!({
        "id": rec.author, "username": if rec.username.is_empty() { &rec.name } else { &rec.username },
        "globalName": rec.name, "bot": rec.bot, "discriminator": "0",
    });
    if let Some(hash) = avatar_hash(&rec.avatar) {
        author["avatar"] = json!(hash);
    }
    let mut message = json!({
        "id": id, "channel_id": channel, "content": rec.body, "timestamp": time::iso(rec.at),
        "author": author, "attachments": attachments, "embeds": [], "mentions": [], "mention_everyone": false,
        "deleted": rec.status != Status::Edited, "editHistory": rec.edits.iter().map(|edit| json!({ "timestamp": time::iso(edit.at), "content": edit.body })).collect::<Vec<_>>(),
        "ghostPinged": rec.status == Status::Ghost || rec.mentions_me, "type": 0,
    });
    if let Some(server) = rec.server() {
        message["guildId"] = json!(server);
    }
    if rec.deleted_at > 0 {
        message["deletedTimestamp"] = json!(time::iso(rec.deleted_at));
    }
    if rec.webhook {
        message["webhookId"] = json!(id);
    }
    json!({ "message_id": id, "channel_id": channel, "status": rec.status, "message": message })
}

/// A record from Equicord's (or this plugin's) export entry.
pub fn from_equicord(entry: &Value) -> Option<Rec> {
    let message = entry.get("message")?;
    let id = message["id"].as_str().or(entry["message_id"].as_str()).filter(|id| !id.is_empty())?;
    let channel = message["channel_id"].as_str().or(entry["channel_id"].as_str()).filter(|id| !id.is_empty())?;
    let at = time::parse_iso(message["timestamp"].as_str()?)?;
    let server = message["guildId"].as_str().or(message["guild_id"].as_str()).filter(|id| !id.is_empty()).unwrap_or("@me");
    let author = &message["author"];
    let author_id = author["id"].as_str().unwrap_or_default();
    let username = author["username"].as_str().unwrap_or_default();
    let name = author["globalName"].as_str().filter(|name| !name.is_empty()).unwrap_or(username);
    let avatar = match author["avatar"].as_str() {
        Some(url) if url.starts_with("https://") => url.to_owned(),
        Some(hash) if !hash.is_empty() && !author_id.is_empty() => format!("https://cdn.discordapp.com/avatars/{author_id}/{hash}.png"),
        _ => String::new(),
    };
    let ghost = message["ghostPinged"].as_bool().unwrap_or(false);
    let edits: Vec<Edit> = message["editHistory"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|edit| Some(Edit { at: time::parse_iso(edit["timestamp"].as_str()?)?, body: edit["content"].as_str()?.to_owned() }))
        .collect();
    let deleted = message["deleted"].as_bool().unwrap_or(false);
    let status = match entry["status"].as_str() {
        Some("GHOST_PINGED") => Status::Ghost,
        Some("EDITED") => Status::Edited,
        Some("DELETED") => Status::Deleted,
        _ if ghost && deleted => Status::Ghost,
        _ if deleted => Status::Deleted,
        _ => Status::Edited,
    };
    if status == Status::Edited && edits.is_empty() {
        return None;
    }
    Some(Rec {
        id: format!("d:{id}"),
        room: format!("discord:{server}:{channel}"),
        status,
        author: author_id.to_owned(),
        name: name.to_owned(),
        username: if username == name { String::new() } else { username.to_owned() },
        avatar,
        body: message["content"].as_str().unwrap_or_default().to_owned(),
        at,
        edits,
        deleted_at: message["deletedTimestamp"].as_str().and_then(time::parse_iso).unwrap_or(0),
        bot: author["bot"].as_bool().unwrap_or(false),
        webhook: message["webhookId"].as_str().is_some_and(|id| !id.is_empty()),
        mentions_me: ghost,
        files: message["attachments"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|file| FileRef {
                name: file["filename"].as_str().unwrap_or("file").to_owned(),
                bytes: file["size"].as_u64().unwrap_or(0),
                content_type: file["content_type"].as_str().unwrap_or_default().to_owned(),
                media: String::new(),
                kept: None,
            })
            .collect(),
    })
}

/// One line of the plain text export.
pub fn line(rec: &Rec, offset_minutes: i64) -> String {
    let when = time::local_text(rec.at, offset_minutes);
    let files = if rec.files.is_empty() { String::new() } else { format!(" with files {:?}", rec.files.iter().map(|file| file.name.as_str()).collect::<Vec<_>>()) };
    let edits: String = rec.edits.iter().map(|edit| format!("\n    was: {:?}", edit.body)).collect();
    let what = match rec.status {
        Status::Deleted => "deleted",
        Status::Ghost => "ghost pinged and deleted",
        Status::Edited => "edited",
    };
    format!("[{when}] {} in {} {what}: {:?}{files}{edits}", rec.name, rec.room, rec.body)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec() -> Rec {
        Rec {
            id: "d:900".into(),
            room: "discord:10:20".into(),
            status: Status::Ghost,
            author: "42".into(),
            name: "Ada".into(),
            username: "ada_l".into(),
            avatar: "https://cdn.discordapp.com/avatars/42/abc123.png".into(),
            body: "hey @you".into(),
            at: 1_767_225_600_000,
            edits: vec![Edit { at: 1_767_225_660_000, body: "hey".into() }],
            deleted_at: 1_767_225_720_000,
            mentions_me: true,
            files: vec![FileRef { name: "cat.png".into(), bytes: 5, content_type: "image/png".into(), ..FileRef::default() }],
            ..Rec::default()
        }
    }

    #[test]
    fn the_export_is_equicords_record_and_comes_back() {
        let exported = to_equicord(&rec());
        assert_eq!(exported["status"], "GHOST_PINGED");
        assert_eq!(exported["message_id"], "900");
        assert_eq!(exported["channel_id"], "20");
        let message = &exported["message"];
        assert_eq!(message["guildId"], "10");
        assert_eq!(message["content"], "hey @you");
        assert_eq!(message["timestamp"], "2026-01-01T00:00:00.000Z");
        assert_eq!(message["author"]["avatar"], "abc123");
        assert_eq!(message["editHistory"][0]["content"], "hey");
        assert_eq!(message["deletedTimestamp"], "2026-01-01T00:02:00.000Z");
        assert_eq!(message["attachments"][0]["filename"], "cat.png");
        let back = from_equicord(&exported).expect("it reads its own file");
        assert_eq!(back.id, "d:900");
        assert_eq!(back.room, "discord:10:20");
        assert_eq!(back.status, Status::Ghost);
        assert_eq!(back.avatar, "https://cdn.discordapp.com/avatars/42/abc123.png");
        assert_eq!((back.body.as_str(), back.at, back.deleted_at), ("hey @you", 1_767_225_600_000, 1_767_225_720_000));
        assert_eq!(back.edits, rec().edits);
        assert_eq!(back.files[0].name, "cat.png");
        assert!(back.mentions_me);
    }

    #[test]
    fn a_dm_has_no_server_and_comes_back_as_one() {
        let mut dm = rec();
        dm.room = "discord:@me:77".into();
        let exported = to_equicord(&dm);
        assert!(exported["message"].get("guildId").is_none());
        assert_eq!(from_equicord(&exported).unwrap().room, "discord:@me:77");
    }

    #[test]
    fn equicords_own_file_reads() {
        let theirs = json!({ "message_id": "5", "channel_id": "6", "status": "EDITED", "message": {
            "id": "5", "channel_id": "6", "guild_id": "7", "content": "now", "timestamp": "2025-05-05T05:05:05.000Z",
            "author": { "id": "9", "username": "zed", "globalName": "Zed", "avatar": "ff00", "bot": false },
            "attachments": [], "embeds": [], "mentions": [], "deleted": false,
            "editHistory": [{ "timestamp": "2025-05-05T05:06:00.000Z", "content": "before" }] } });
        let rec = from_equicord(&theirs).unwrap();
        assert_eq!((rec.room.as_str(), rec.name.as_str(), rec.username.as_str()), ("discord:7:6", "Zed", "zed"));
        assert_eq!(rec.status, Status::Edited);
        assert_eq!(rec.edits[0].body, "before");
        // Not a record: no id, a nonsense date, or an "edited" one with no edits.
        assert!(from_equicord(&json!({ "message": { "channel_id": "6", "timestamp": "2025-05-05" } })).is_none());
        assert!(from_equicord(&json!({ "message": { "id": "1", "channel_id": "6", "timestamp": "nope" } })).is_none());
        assert!(from_equicord(&json!({ "status": "EDITED", "message": { "id": "1", "channel_id": "6", "timestamp": "2025-05-05" } })).is_none());
    }

    #[test]
    fn the_text_line_says_what_happened() {
        let line = line(&rec(), 0);
        assert!(line.starts_with("[2026-01-01 00:00] Ada in discord:10:20 ghost pinged and deleted: \"hey @you\""), "{line}");
        assert!(line.contains("was: \"hey\"") && line.contains("cat.png"));
    }
}
