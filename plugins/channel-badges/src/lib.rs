//! ChannelBadges: badges on channels in the channel list, by what kind of channel each is.
//!
//! A port of Equicord's ChannelBadges (GPL-3.0-or-later, creations, thororen). The original draws
//! a pill after a channel's name: its type (Text, Voice, Category, News, Stage, Forum, Media,
//! Directory, the threads) and, before it, Locked, NSFW and Rules. Here each is one of the
//! channel row's badges (`ui.mark_row`), from the open server's rooms (`rooms.list`). Yapfast
//! tells a plugin whether a channel is NSFW, and the server's rules channel (`servers.details`),
//! and, since host-r20, its `kind` (text, voice, stage, announcement, forum, media, rules, thread); a channel somebody is
//! in counts as Voice, so until then those are the badges that can show.

use std::collections::HashSet;

use kit::look::BadgeLook;
use kit::rows::{self, RowMark};
use kit::text::discord_id;
use kit::ui::hex_colour;
use kit::{Host, MemberBadge};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// Every badge: its key, the name in settings, the words it says, and its tone (the theme's colour for it).
pub const TYPES: &[(&str, &str, &str, &str)] = &[
    ("text", "Text", "Text", "accent"),
    ("voice", "Voice", "Voice", "success"),
    ("category", "Category", "Category", "muted"),
    ("announcement", "Announcement", "News", "warning"),
    ("announcement_thread", "Announcement Thread", "News Thread", "accent"),
    ("public_thread", "Public Thread", "Thread", "accent"),
    ("private_thread", "Private Thread", "Private Thread", "accent"),
    ("stage", "Stage", "Stage", "accent"),
    ("directory", "Directory", "Directory", "warning"),
    ("forum", "Forum", "Forum", "accent"),
    ("media", "Media", "Media", "accent"),
    ("nsfw", "NSFW", "NSFW", "danger"),
    ("locked", "Locked", "Locked", "muted"),
    ("rules", "Rules", "Rules", "accent"),
    ("unknown", "Unknown", "Unknown", "muted"),
];

/// What the tooltip says of the three conditions, as the original's titles do.
const TITLES: &[(&str, &str)] = &[
    ("locked", "This channel is locked."),
    ("nsfw", "This channel is marked as NSFW."),
    ("rules", "This channel is the server rules channel."),
];

/// The settings page: one section per badge, its three settings.
pub fn sections() -> Vec<(String, Vec<String>)> {
    let mut parts = vec![("Badges".to_owned(), vec!["one_badge".to_owned(), "follow_theme".to_owned(), "badge_look".to_owned(), "show_tooltip".to_owned()])];
    for (key, name, _, _) in TYPES {
        parts.push((format!("{name} badge"), vec![format!("show_{key}"), format!("label_{key}"), format!("colour_{key}")]));
    }
    parts
}

/// The badge a room's `kind` word names; a word nobody knows is Unknown, no word is none.
pub fn kind_of(room: &Value) -> Option<&'static str> {
    let word = room["kind"].as_str().unwrap_or_default().trim().to_lowercase().replace([' ', '-'], "_");
    let key = match word.as_str() {
        "" => return room["voice"].as_array().is_some_and(|people| !people.is_empty()).then_some("voice"),
        "text" | "guild_text" | "channel" | "rules" => "text",
        "voice" | "guild_voice" => "voice",
        "category" | "guild_category" => "category",
        "announcement" | "news" | "guild_announcement" => "announcement",
        "announcement_thread" | "news_thread" => "announcement_thread",
        "thread" | "public_thread" => "public_thread",
        "private_thread" => "private_thread",
        "stage" | "stage_voice" | "guild_stage_voice" => "stage",
        "directory" | "guild_directory" => "directory",
        "forum" | "guild_forum" => "forum",
        "media" | "guild_media" => "media",
        _ => "unknown",
    };
    TYPES.iter().find(|(one, ..)| *one == key).map(|(one, ..)| *one)
}

/// The badges of one channel, in the original's order: the conditions that hold and are on, then its type; with
/// `one` only the first condition, or the type when none holds.
pub fn plan(locked: bool, nsfw: bool, rules: bool, kind: Option<&'static str>, on: impl Fn(&str) -> bool, one: bool) -> Vec<&'static str> {
    let conditions: Vec<&'static str> = [("locked", locked), ("nsfw", nsfw), ("rules", rules)]
        .into_iter()
        .filter(|(key, holds)| *holds && on(key))
        .map(|(key, _)| key)
        .collect();
    let typed = kind.filter(|key| on(key));
    if one {
        return conditions.first().copied().or(typed).into_iter().collect();
    }
    let mut out = conditions;
    out.extend(typed);
    out
}

/// A room's bare channel id.
fn bare(id: &str) -> &str {
    id.rsplit(':').next().unwrap_or(id)
}

#[derive(Default)]
struct ChannelBadges {
    host: Host,
    started: bool,
    /// The open server's bare id, and its rules channel's.
    server: String,
    rules: Option<String>,
    rules_for: String,
    /// The rooms carrying a mark now.
    marked: HashSet<String>,
}

impl ChannelBadges {
    fn start(&mut self) {
        if self.started {
            return;
        }
        self.started = true;
        self.host.load(MANIFEST);
        self.host.read_all();
        if let Some(answer) = self.host.ask("rooms.selected", json!({}), "selected") {
            self.reply("selected", &answer);
        }
        self.refresh();
    }

    fn page(&self) {
        let parts = sections();
        let borrowed: Vec<(&str, Vec<&str>)> = parts.iter().map(|(title, keys)| (title.as_str(), keys.iter().map(String::as_str).collect())).collect();
        let slices: Vec<(&str, &[&str])> = borrowed.iter().map(|(title, keys)| (*title, keys.as_slice())).collect();
        kit::form::show(Some("Each channel's kind, NSFW, lock and the server's rules channel come from Yapfast; Category and Directory badges have no row to go on, and archived threads aren't listed."), &slices);
    }

    fn on(&self, key: &str) -> bool {
        self.host.boolean(&format!("show_{key}"))
    }

    fn badge(&self, key: &str) -> Option<MemberBadge> {
        let (_, _, default, tone) = TYPES.iter().find(|(one, ..)| *one == key)?;
        let label = self.host.string(&format!("label_{key}"));
        let words = if label.trim().is_empty() { (*default).to_owned() } else { label.trim().to_owned() };
        let mut badge = MemberBadge::new(&words, tone);
        if !self.host.boolean("follow_theme")
            && let Some(colour) = hex_colour(&self.host.string(&format!("colour_{key}")))
        {
            badge = badge.colour(&colour);
        }
        if let Some(look) = BadgeLook::parse(&self.host.string("badge_look")) {
            badge = badge.look(look);
        }
        Some(badge)
    }

    fn read_rules(&mut self) {
        if self.server.is_empty() || self.rules_for == self.server {
            return;
        }
        self.rules_for = self.server.clone();
        self.rules = None;
        let tag = format!("about:{}", self.server);
        if let Some(answer) = self.host.ask("servers.details", json!({ "server": self.server }), &tag) {
            self.reply(&tag, &answer);
        }
    }

    /// An answer, at once or later.
    fn reply(&mut self, tag: &str, answer: &HostReturn) {
        let HostReturn::Ok(value) = answer else { return };
        match tag {
            "selected" => {
                self.server = value["server"].as_str().and_then(discord_id).unwrap_or_default().to_owned();
            }
            "rooms" => {
                if let Value::Array(list) = value {
                    self.apply(list);
                }
            }
            _ if tag.strip_prefix("about:") == Some(self.server.as_str()) => {
                self.rules = value["rules_channel"].as_str().map(|id| bare(id).to_owned());
                self.rooms_again();
            }
            _ => {}
        }
    }

    fn rooms_again(&mut self) {
        if let Some(answer) = self.host.ask("rooms.list", json!({}), "rooms") {
            self.reply("rooms", &answer);
        }
    }

    /// Marks every channel of the open server, and takes the marks of the rooms that went.
    fn refresh(&mut self) {
        self.read_rules();
        self.rooms_again();
    }

    fn apply(&mut self, rooms: &[Value]) {
        let one = self.host.boolean("one_badge");
        let tooltips = self.host.boolean("show_tooltip");
        let mut now = HashSet::new();
        for room in rooms {
            let Some(id) = room["id"].as_str() else { continue };
            let here = room["server"].as_str().and_then(discord_id) == Some(self.server.as_str());
            if !here || room["dm"].as_bool().unwrap_or(false) || room["category"].as_bool().unwrap_or(false) {
                continue;
            }
            let locked = room["locked"].as_bool().unwrap_or(false) || room["archived"].as_bool().unwrap_or(false);
            let nsfw = room["nsfw"].as_bool().unwrap_or(false);
            let rules = self.rules.as_deref() == Some(bare(id));
            let keys = plan(locked, nsfw, rules, kind_of(room), |key| self.on(key), one);
            if keys.is_empty() {
                continue;
            }
            let mut mark = RowMark::room(id);
            let mut lines = Vec::new();
            for key in &keys {
                if let Some(badge) = self.badge(key) {
                    mark = mark.badge(badge);
                }
                let title = TITLES.iter().find(|(one, _)| one == key).map_or_else(|| self.host.string(&format!("label_{key}")), |(_, words)| (*words).to_owned());
                lines.push(title);
            }
            if tooltips {
                mark = mark.tooltip(&lines.join("\n"));
            }
            mark.send();
            now.insert(id.to_owned());
        }
        for gone in self.marked.difference(&now) {
            let _ = rows::clear(Some(gone)).call();
        }
        self.marked = now;
    }
}

impl Plugin for ChannelBadges {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.start();
        self.page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        self.start();
        let answers = self.host.absorb(ctx);
        for (tag, answer) in &answers.replies {
            self.reply(tag, answer);
        }
        if answers.touched() {
            self.refresh();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        self.start();
        if matches!(event, Event::RoomSelected(_)) {
            let server = event.payload()["server"].as_str().and_then(discord_id).unwrap_or_default().to_owned();
            if !server.is_empty() && server != self.server {
                self.server = server;
            }
            self.refresh();
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        if let Input::Widget { slot, id, .. } = input
            && slot == "settings.page"
            && id == "#opened"
        {
            self.page();
        }
    }
}

yapfast_plugin!(ChannelBadges);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_parses_and_every_setting_has_a_place() {
        let manifest: Value = yapfast_pdk::json::from_str(MANIFEST).expect("the manifest is JSON");
        let keys: Vec<String> = manifest["settings"].as_array().unwrap().iter().map(|s| s["key"].as_str().unwrap().to_owned()).collect();
        assert_eq!(keys.len(), 3 + 3 * TYPES.len());
        let placed: Vec<String> = sections().into_iter().flat_map(|(_, keys)| keys).collect();
        for key in &keys {
            assert!(placed.contains(key), "{key} has no section");
        }
    }

    #[test]
    fn kinds_read_as_the_original_numbers_them() {
        assert_eq!(kind_of(&json!({ "kind": "text" })), Some("text"));
        assert_eq!(kind_of(&json!({ "kind": "GUILD_VOICE" })), Some("voice"));
        assert_eq!(kind_of(&json!({ "kind": "news thread" })), Some("announcement_thread"));
        assert_eq!(kind_of(&json!({ "kind": "thread" })), Some("public_thread"));
        assert_eq!(kind_of(&json!({ "kind": "rules" })), Some("text"), "a rules channel is a text channel with the Rules badge");
        assert_eq!(kind_of(&json!({ "kind": "stage" })), Some("stage"));
        assert_eq!(kind_of(&json!({ "kind": "something new" })), Some("unknown"));
        assert_eq!(kind_of(&json!({})), None, "no word, nobody in it: the type is not known");
        assert_eq!(kind_of(&json!({ "voice": [{ "id": "1" }] })), Some("voice"));
    }

    #[test]
    fn one_badge_takes_the_first_condition_else_the_type() {
        let all = |_: &str| true;
        assert_eq!(plan(true, true, true, Some("text"), all, false), ["locked", "nsfw", "rules", "text"]);
        assert_eq!(plan(false, true, false, Some("text"), all, false), ["nsfw", "text"]);
        assert_eq!(plan(true, true, false, Some("text"), all, true), ["locked"]);
        assert_eq!(plan(false, false, false, Some("text"), all, true), ["text"]);
        assert_eq!(plan(false, false, false, None, all, true), Vec::<&str>::new());
        let no_nsfw = |key: &str| key != "nsfw";
        assert_eq!(plan(false, true, false, Some("voice"), no_nsfw, true), ["voice"], "a switched-off condition is skipped");
        assert_eq!(plan(false, false, false, Some("text"), |key| key != "text", false), Vec::<&str>::new());
    }
}
