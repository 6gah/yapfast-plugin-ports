//! Hop On: offers a link when a message matches your pattern.
//!
//! Re-implemented from the behaviour of Equicord's HopOn (GPL-3.0); no code of
//! it is used. Yapfast hands an address to the system only behind a click, so
//! the match shows a toast with a button, not an address opened on its own.

use std::collections::HashSet;

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use regex_lite::RegexBuilder;
use yapfast_pdk::json::json;
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct HopOn {
    host: Host,
    room: String,
    /// The people blocked on Discord, by their bare id: the original skips them.
    blocked: HashSet<String>,
}

/// Whether `body` matches the pattern, ignoring case; a pattern that doesn't
/// compile matches nothing.
pub fn matches(pattern: &str, body: &str) -> bool {
    if pattern.trim().is_empty() {
        return false;
    }
    RegexBuilder::new(pattern).case_insensitive(true).build().is_ok_and(|re| re.is_match(body))
}

/// What an address opens, in words: the game or app for a launcher link, else
/// the site.
/// A live message's raw text as a person reads it: `<@id>` and friends are
/// ids, not words, so a toast shows `@user`, `#channel`, `:emoji:` instead.
pub fn readable(raw: &str) -> String {
    let mut out = String::new();
    let mut rest = raw;
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        let Some(end) = tail.find('>') else { break };
        let inner = &tail[1..end];
        let word = if inner.starts_with("@&") {
            Some("@role".to_owned())
        } else if inner.starts_with('@') {
            Some("@user".to_owned())
        } else if inner.starts_with('#') {
            Some("#channel".to_owned())
        } else if let Some(emoji) = inner.strip_prefix("a:").or_else(|| inner.strip_prefix(':')) {
            emoji.split(':').next().filter(|name| !name.is_empty()).map(|name| format!(":{name}:"))
        } else if inner.starts_with("t:") {
            Some("a date".to_owned())
        } else {
            None
        };
        match word {
            Some(word) if inner.len() < 80 && !inner.contains(char::is_whitespace) => {
                out.push_str(&word);
                rest = &tail[end + 1..];
            }
            _ => {
                out.push('<');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

pub fn opens(url: &str) -> String {
    let url = url.trim();
    if url.to_ascii_lowercase().contains("fortnite") {
        return "Fortnite".to_owned();
    }
    let Some((scheme, rest)) = url.split_once(':') else { return "a link".to_owned() };
    match scheme.to_ascii_lowercase().as_str() {
        "com.epicgames.launcher" => "the Epic Games Launcher".to_owned(),
        "steam" => "Steam".to_owned(),
        "roblox" => "Roblox".to_owned(),
        "spotify" => "Spotify".to_owned(),
        "discord" => "Discord".to_owned(),
        "minecraft" => "Minecraft".to_owned(),
        "battlenet" => "Battle.net".to_owned(),
        "origin2" => "the EA app".to_owned(),
        "uplay" => "Ubisoft Connect".to_owned(),
        _ => rest.trim_start_matches('/').split(['/', '?', '#']).next().filter(|host| !host.is_empty()).unwrap_or("a link").to_owned(),
    }
}

impl HopOn {
    /// Reads who is blocked (`people.blocked`), as Quick Reply does.
    fn refresh(&mut self) {
        if let Some(HostReturn::Ok(list)) = self.host.ask(method::PEOPLE_BLOCKED, json!({}), "blocked") {
            self.keep(&list);
        }
    }

    fn keep(&mut self, list: &yapfast_pdk::json::Value) {
        self.blocked = list.as_array().into_iter().flatten().filter_map(|one| one["id"].as_str().map(|id| kit::text::person_id(id).to_owned())).collect();
    }

    /// The open conversation: the last one selected (a plugin that starts with one
    /// open hears of it first, with `start: true`).
    fn open_room(&mut self) {
    }
}

impl Plugin for HopOn {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.refresh();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        for (tag, answer) in self.host.absorb(ctx).replies {
            if let (true, HostReturn::Ok(list)) = (tag == "blocked", answer) {
                self.keep(&list);
            }
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        match &event {
            Event::RoomSelected(_) => self.room = event.room().unwrap_or_default().to_owned(),
            Event::MessageCreate(_) => {
                self.open_room();
                if event.room() != Some(self.room.as_str()) || (event.is_own() && !self.host.boolean("own")) {
                    return Ok(());
                }
                let Some(message) = event.message() else { return Ok(()) };
                if matches(&self.host.string("regex"), &message.body) {
                    self.refresh();
                    if !message.author.own && self.blocked.contains(kit::text::person_id(&message.author.id)) {
                        return Ok(());
                    }
                    let who = message.author.display_name.clone().unwrap_or(message.author.name.clone());
                    // Who said what, and what the button opens.
                    let url = self.host.string("url");
                    ui::set_slot(
                        "toast",
                        ui::tree([ui::row([ui::list_row(
                            "",
                            &ui::clip(&format!("{who}: {}", readable(message.body.trim())), 80),
                            &format!("Opens {}", opens(&url)),
                            false,
                            [ui::small(ui::primary("hop", "Open"))],
                        )])]),
                    );
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        if let Input::Widget { id, .. } = input
            && id == "hop"
        {
            let url = self.host.string("url");
            if !url.trim().is_empty() {
                kit::post(method::OPEN_URL, json!({ "url": url.trim() }));
            }
            ui::clear_slot("toast");
        }
    }
}

yapfast_plugin!(HopOn);

#[cfg(test)]
mod tests {
    use super::{matches, opens, readable};

    #[test]
    fn raw_tokens_read_as_words() {
        assert_eq!(readable("hi <@123456789012345678> in <#1234> <:wave:99> <a:dance:98> <@&5> <t:1:R> a<b"), "hi @user in #channel :wave: :dance: @role a date a a<b");
    }

    #[test]
    fn what_it_opens() {
        assert_eq!(opens("com.epicgames.launcher://apps/fn%3AFortnite?action=launch"), "Fortnite");
        assert_eq!(opens("steam://run/1"), "Steam");
        assert_eq!(opens("https://example.test/play"), "example.test");
    }

    #[test]
    fn patterns() {
        assert!(matches("hop on (?:fortnite|fn)", "Everyone HOP ON FN now"));
        assert!(!matches("hop on (?:fortnite|fn)", "hop off"));
        assert!(!matches("(", "anything"));
        assert!(!matches("", "anything"));
    }
}
