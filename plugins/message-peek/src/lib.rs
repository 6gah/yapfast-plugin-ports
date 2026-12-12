//! Message Peek: the last message of each DM under its name, and how long ago it was.
//!
//! Re-implemented from the behaviour of Equicord's MessagePeek (GPL-3.0-or-later, prism and justjxke); no code of
//! it is used. Yapfast lets a plugin put its own words under a DM's name (`ui.mark_row` `line`, host-r19) and a badge
//! after it; the plugin keeps the last message of each DM from messages that arrive and from one message asked of
//! each of the first 25 DMs, five at a time three seconds apart as the original does.

use std::collections::HashMap;

use kit::look::BadgeLook;
use kit::rows::{self, RowMark};
use kit::{Host, MemberBadge};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const FIRST: usize = 25;
const BATCH: usize = 5;
const GAP_MS: u64 = 3_000;
const REFRESH_MS: u64 = 60_000;

/// What the last message of a DM was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Last {
    pub at: u64,
    pub who: String,
    pub own: bool,
    pub text: String,
}

/// "5m", "3h", "2d", "4mo" or "1y", as the original's timestamp.
pub fn ago(now: u64, at: u64) -> String {
    let diff = now.saturating_sub(at);
    let (minutes, hours, days) = (diff / 60_000, diff / 3_600_000, diff / 86_400_000);
    if days >= 365 {
        format!("{}y", days / 365)
    } else if days >= 30 {
        format!("{}mo", days / 30)
    } else if days > 0 {
        format!("{days}d")
    } else if hours > 0 {
        format!("{hours}h")
    } else {
        format!("{}m", minutes.max(1))
    }
}

fn plural(n: usize, word: &str) -> String {
    if n == 1 { format!("1 {word}") } else { format!("{n} {word}s") }
}

/// What a message says for the preview: its words, or what it carries.
pub fn said(message: &Value) -> Option<String> {
    let body = message["body"].as_str().unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ");
    if !body.is_empty() {
        let gif = body.split(' ').any(|word| {
            let word = word.to_ascii_lowercase();
            word.starts_with("http") && (word.split(['?', '#']).next().is_some_and(|url| url.ends_with(".gif")) || ["tenor.com", "giphy.com", "klipy.com"].iter().any(|site| word.contains(site)))
        });
        return Some(if gif { "sent a GIF".to_owned() } else { body });
    }
    if message["flags"].as_u64().unwrap_or(0) & 8192 != 0 {
        return Some("voice message".to_owned());
    }
    let files = message["attachments"].as_array().filter(|list| !list.is_empty());
    if let Some(files) = files {
        let kind = |file: &Value| {
            let name = file["name"].as_str().or(file["filename"].as_str()).unwrap_or_default().to_ascii_lowercase();
            let ext = name.rsplit('.').next().unwrap_or_default();
            match ext {
                "gif" => "GIF",
                "png" | "jpg" | "jpeg" | "webp" | "avif" | "bmp" => "image",
                "mp4" | "mov" | "webm" | "mkv" => "video",
                _ => "file",
            }
        };
        let first = kind(&files[0]);
        let same = files.iter().all(|file| kind(file) == first);
        return Some(plural(files.len(), if same { first } else { "file" }));
    }
    message["stickers"][0]["name"].as_str().map(str::to_owned).or_else(|| message["stickers"].as_array().filter(|s| !s.is_empty()).map(|_| "sticker".to_owned()))
}

/// The last message from a message view.
pub fn last_of(message: &Value, own_prefix: bool) -> Option<Last> {
    let text = said(message)?;
    let author = &message["author"];
    let own = author["own"].as_bool().unwrap_or(false);
    let who = author["display_name"].as_str().filter(|n| !n.is_empty()).or(author["name"].as_str()).unwrap_or_default().to_owned();
    Some(Last { at: message["at"].as_u64().unwrap_or(0), who: if own && own_prefix { "You".to_owned() } else { who }, own, text })
}

#[derive(Default)]
struct Peek {
    host: Host,
    last: HashMap<String, Last>,
    /// DMs still to look up, and those marked now.
    queue: Vec<String>,
    marked: Vec<String>,
    started: bool,
}

impl Peek {
    fn dms(&self) -> Vec<(String, bool)> {
        match kit::request::Request::new(method::ROOMS_LIST, json!({})).call() {
            HostReturn::Ok(Value::Array(list)) => list
                .iter()
                .filter(|room| room["dm"].as_bool().unwrap_or(false))
                .filter_map(|room| Some((room["id"].as_str()?.to_owned(), room["muted"].as_bool().unwrap_or(false))))
                .collect(),
            _ => Vec::new(),
        }
    }

    fn apply(&mut self) {
        let now = kit::now_ms();
        let (preview, time, hide_muted) = (self.host.boolean("preview"), self.host.boolean("time"), self.host.boolean("hide_muted"));
        let max_age: u64 = self.host.string("max_age").parse().unwrap_or(0);
        let mut now_marked = Vec::new();
        for (room, muted) in self.dms() {
            let Some(last) = self.last.get(&room) else { continue };
            if (hide_muted && muted) || (max_age > 0 && now.saturating_sub(last.at) > max_age) {
                continue;
            }
            let mut mark = RowMark::room(&room);
            if preview {
                mark = mark.line(&format!("{}: {}", last.who, last.text));
            }
            if time {
                mark = mark.badge(MemberBadge::new(&ago(now, last.at), "muted").look(BadgeLook::Plain));
            }
            if mark.send() {
                now_marked.push(room);
            }
        }
        for room in std::mem::take(&mut self.marked) {
            if !now_marked.contains(&room) {
                rows::clear(Some(&room)).done();
            }
        }
        self.marked = now_marked;
    }

    fn next_batch(&mut self) {
        let take = BATCH.min(self.queue.len());
        for room in self.queue.drain(..take).collect::<Vec<_>>() {
            if let Some(answer) = self.host.ask(method::MESSAGES_HISTORY, json!({ "room": room, "limit": 1 }), &format!("h:{room}")) {
                self.keep(&room, &answer);
            }
        }
        if !self.queue.is_empty() {
            let _ = yapfast_pdk::timers::after(GAP_MS, "batch");
        }
    }

    fn keep(&mut self, room: &str, answer: &HostReturn) {
        if let HostReturn::Ok(Value::Array(list)) = answer
            && let Some(last) = list.last().and_then(|message| last_of(message, self.host.boolean("own_prefix")))
        {
            self.last.entry(room.to_owned()).or_insert(last);
        }
    }
}

impl Plugin for Peek {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        if !self.started {
            self.started = true;
            if self.host.boolean("fetch") {
                self.queue = self.dms().into_iter().map(|(room, _)| room).take(FIRST).collect();
                self.next_batch();
            }
            let _ = yapfast_pdk::timers::after(REFRESH_MS, "refresh");
        }
        self.apply();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let mut changed = answers.touched();
        for (tag, answer) in &answers.replies {
            if let Some(room) = tag.strip_prefix("h:") {
                self.keep(room, answer);
                changed = true;
            }
        }
        if changed {
            self.apply();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        let Some(room) = event.room().filter(|room| room.starts_with("discord:@me:")).map(str::to_owned) else { return Ok(()) };
        if event.kind().to_string() == "message_delete" {
            self.last.remove(&room);
        } else if let Some(message) = event.message() {
            let view = yapfast_pdk::json::to_value(&message).unwrap_or(Value::Null);
            if let Some(last) = last_of(&view, self.host.boolean("own_prefix")) {
                self.last.insert(room, last);
            }
        }
        self.apply();
        Ok(())
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        match tag {
            "batch" => self.next_batch(),
            "refresh" => {
                self.apply();
                let _ = yapfast_pdk::timers::after(REFRESH_MS, "refresh");
            }
            _ => {}
        }
        Ok(())
    }
}

yapfast_plugin!(Peek);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_parses() {
        let manifest: Value = yapfast_pdk::json::from_str(super::MANIFEST).expect("the manifest is JSON");
        assert!(manifest["settings"].is_array());
    }

    #[test]
    fn time_reads_like_the_originals() {
        let m = 60_000;
        assert_eq!(ago(10 * m, 10 * m), "1m");
        assert_eq!(ago(10 * m, 5 * m), "5m");
        assert_eq!(ago(3 * 60 * m, 0), "3h");
        assert_eq!(ago(2 * 1440 * m, 0), "2d");
        assert_eq!(ago(60 * 1440 * m, 0), "2mo");
        assert_eq!(ago(800 * 1440 * m, 0), "2y");
    }

    #[test]
    fn what_a_message_carries_reads_as_what_it_is() {
        assert_eq!(said(&json!({ "body": "  see you\n at 8 " })).as_deref(), Some("see you at 8"));
        assert_eq!(said(&json!({ "body": "https://tenor.com/view/x" })).as_deref(), Some("sent a GIF"));
        assert_eq!(said(&json!({ "body": "", "flags": 8192 })).as_deref(), Some("voice message"));
        assert_eq!(said(&json!({ "body": "", "attachments": [{ "name": "a.png" }, { "name": "b.JPG" }] })).as_deref(), Some("2 images"));
        assert_eq!(said(&json!({ "body": "", "attachments": [{ "name": "a.png" }, { "name": "b.zip" }] })).as_deref(), Some("2 files"));
        assert_eq!(said(&json!({ "body": "", "stickers": [{ "name": "wave" }] })).as_deref(), Some("wave"));
        assert_eq!(said(&json!({ "body": "" })), None);
    }

    #[test]
    fn your_own_message_says_you() {
        let message = json!({ "body": "ok", "at": 5, "author": { "own": true, "name": "me", "display_name": "Me" } });
        assert_eq!(last_of(&message, true).unwrap().who, "You");
        assert_eq!(last_of(&message, false).unwrap().who, "Me");
    }
}
