//! Mention Avatars: a small round avatar inside each @mention of a person.
//!
//! Re-implemented from the behaviour of Vencord's MentionAvatars (GPL-3.0); no
//! code of it is used. A decoration's `pictures` set a picture beside a
//! person's mentions by their id, and Yapfast matches the id to the mention, so
//! a guess that names nobody the message mentions draws nothing. A decoration
//! is told the text with `@Name` for each mention, but a message's `body_raw`
//! (in its events and `messages.get`) keeps Discord's `<@id>`, so the ids of
//! who is mentioned are read from there, and each person's avatar from
//! `people.get`, which carries the address of anyone Yapfast knows.

use std::collections::{HashMap, HashSet};

use kit::{Decorate, DecorateRequest, Decoration, Host, Picture, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// People and messages remembered, the most a long session keeps.
const KNOWN: usize = 4000;

/// What the plugin knows of one person.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Person {
    /// Their name to show on hover.
    pub name: String,
    /// Their avatar's address on Discord's CDN, when Yapfast gave one.
    pub avatar: Option<String>,
    pub bot: bool,
}

/// The avatar `url` at a size that suits a line of text, when it is on
/// Discord's CDN; `None` for anything else, which a decoration may not use.
pub fn small(url: &str) -> Option<String> {
    let lower = url.to_ascii_lowercase();
    if !(lower.starts_with("https://cdn.discordapp.com/") || lower.starts_with("https://media.discordapp.net/")) {
        return None;
    }
    if url.chars().any(char::is_whitespace) || url.len() > 2000 {
        return None;
    }
    let bare = url.split(['?', '#']).next().unwrap_or(url);
    Some(format!("{bare}?size=32"))
}

/// Discord's default avatar for an account with no picture of its own, as
/// Discord picks it for the new usernames: `(id >> 22) % 6`.
pub fn default_avatar(id: &str) -> Option<String> {
    let number: u64 = id.parse().ok()?;
    Some(format!("https://cdn.discordapp.com/embed/avatars/{}.png", (number >> 22) % 6))
}

/// The ids of the people a message mentions, `<@id>` or `<@!id>` in its raw
/// text, in order and once each; role (`<@&id>`) and channel mentions aren't
/// people.
pub fn mentioned(raw: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut rest = raw;
    while let Some(at) = rest.find("<@") {
        rest = &rest[at + 2..];
        let Some(end) = rest.find('>') else { break };
        let id = rest[..end].strip_prefix('!').unwrap_or(&rest[..end]);
        if kit::text::is_snowflake(id) && !found.iter().any(|known| known == id) {
            found.push(id.to_owned());
        }
        rest = &rest[end..];
    }
    found
}

#[derive(Default)]
struct Avatars {
    host: Host,
    people: HashMap<String, Person>,
    /// Who each message mentions, by message id, once it has been read.
    mentions: HashMap<String, Vec<String>>,
    /// Messages and people already asked about, so each is asked once.
    asked: HashSet<String>,
    me: Option<String>,
}

impl Avatars {
    fn forget_some(&mut self) {
        if self.mentions.len() >= KNOWN {
            let drop: Vec<String> = self.mentions.keys().take(KNOWN / 4).cloned().collect();
            for id in drop {
                self.mentions.remove(&id);
            }
        }
        if self.people.len() >= KNOWN {
            let drop: Vec<String> = self.people.keys().take(KNOWN / 4).cloned().collect();
            for id in drop {
                self.people.remove(&id);
                self.asked.remove(&format!("person:{id}"));
            }
        }
    }

    /// One person as calls and events name them: `{ id, name, display_name?, bot?, avatar? }`;
    /// whether it taught anything new.
    fn learn_view(&mut self, view: &Value) -> bool {
        let Some(id) = view["id"].as_str().map(kit::text::person_id).filter(|id| kit::text::is_snowflake(id)) else { return false };
        self.forget_some();
        let id = id.to_owned();
        let person = self.people.entry(id).or_default();
        let before = person.clone();
        if let Some(name) = ["display_name", "name", "username"].iter().find_map(|key| view[*key].as_str().filter(|name| !name.trim().is_empty())) {
            person.name = name.trim().to_owned();
        }
        if view["bot"] == true {
            person.bot = true;
        }
        if let Some(avatar) = view["avatar"].as_str().and_then(small) {
            person.avatar = Some(avatar);
        }
        *person != before
    }

    /// Reads who a message mentions from its raw text, and asks for the
    /// people it hasn't a picture of; whether the row's answer may change.
    fn learn_message(&mut self, message: &str, raw: &str) -> bool {
        let ids = mentioned(raw);
        if self.mentions.get(message) == Some(&ids) {
            return false;
        }
        self.forget_some();
        for id in &ids {
            self.want(id);
        }
        self.mentions.insert(message.to_owned(), ids);
        true
    }

    /// Asks `people.get` for someone not asked about yet.
    fn want(&mut self, id: &str) {
        if self.people.get(id).is_some_and(|person| person.avatar.is_some()) || !self.asked.insert(format!("person:{id}")) {
            return;
        }
        self.ask(method::PEOPLE_GET, json!({ "person": id }), &format!("person:{id}"));
    }

    fn ask(&mut self, method: &str, payload: Value, tag: &str) {
        if let Some(answer) = self.host.ask(method, payload, tag) {
            self.reply(tag, answer);
        }
    }

    /// An answer, at once or later; whether it taught anything new.
    fn reply(&mut self, tag: &str, answer: HostReturn) -> bool {
        let HostReturn::Ok(value) = answer else { return false };
        if tag == "me" {
            if let Some(id) = value["id"].as_str().filter(|id| kit::text::is_snowflake(id)) {
                self.me = Some(id.to_owned());
            }
            return self.learn_view(&value);
        }
        if tag.starts_with("person:") {
            return self.learn_view(&value);
        }
        false
    }
}

impl Decorate for Avatars {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        if request.own && !self.host.boolean("own_messages") {
            return None;
        }
        if !request.body.contains('@') {
            return None;
        }
        // Who is mentioned: from the row's Discord text, or from the message's
        // event when that came first.
        if !self.mentions.contains_key(&request.message) && !request.body_raw.is_empty() {
            self.learn_message(&request.message, &request.body_raw);
        }
        let ids = self.mentions.get(&request.message)?.clone();
        let after = self.host.string("position") == "after";
        let fallback = self.host.string("fallback") == "default";
        let own = self.host.boolean("own");
        let bots = self.host.boolean("bots");
        let tooltip = self.host.boolean("tooltip");
        let mut pictures = Vec::new();
        for id in ids {
            if pictures.len() == Picture::MAX {
                break;
            }
            let person = self.people.get(&id).cloned().unwrap_or_default();
            if (!own && self.me.as_deref() == Some(id.as_str())) || (!bots && person.bot) {
                continue;
            }
            let Some(src) = person.avatar.clone().or_else(|| fallback.then(|| default_avatar(&id)).flatten()) else { continue };
            let mut picture = Picture::at_mention(src, id).round(true).after(after);
            if tooltip && !person.name.is_empty() {
                picture = picture.tip(&kit::ui::clip(&person.name, 64));
            }
            pictures.push(picture);
        }
        Decoration { pictures, ..Decoration::default() }.into_answer()
    }
}

/// The two-way selects, drawn on the page as segmented controls: (key,
/// label, description, [(value, words)]).
const SEGMENTED: [(&str, &str, &str, [(&str, &str); 2]); 2] = [
    ("position", "Where the avatar goes", "Before the name is where Discord puts its own.", [("before", "Before the name"), ("after", "After the name")]),
    (
        "fallback",
        "People Yapfast has no picture of",
        "A mention of someone Yapfast knows nothing about (they are in no list you've opened and haven't written) can show Discord's default avatar (not their own), or nothing.",
        [("none", "Nothing"), ("default", "Discord's default")],
    ),
];

impl Avatars {
    /// The settings page: the two choices as segmented controls and the
    /// manifest's form, in two groups.
    fn page(&self) {
        let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
        let mut avatar: Vec<Value> = SEGMENTED
            .iter()
            .map(|(key, label, description, options)| {
                let words: Vec<&str> = options.iter().map(|(_, words)| *words).collect();
                let now = self.host.string(key);
                let chosen = options.iter().find(|(value, _)| *value == now).unwrap_or(&options[0]).1;
                // Not the key itself: Yapfast shows a setting's saved value in
                // a cell named by its key, which isn't one of these words.
                ui::row([ui::setting(label, description, ui::segmented(&format!("seg.{key}"), &words, chosen))])
            })
            .collect();
        avatar.push(form(&["tooltip"]));
        let mut rows = ui::group("The avatar", avatar);
        rows.extend(ui::group("Whose mentions", [form(&["own", "bots", "own_messages"])]));
        ui::set_slot("settings.page", ui::tree(rows));
    }
}

impl Plugin for Avatars {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        self.page();
        self.ask(method::ACCOUNT_ME, json!({}), "me");
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let touched = answers.touched();
        let mut changed = touched;
        for (tag, answer) in answers.replies {
            changed |= self.reply(&tag, answer);
        }
        if touched {
            self.page();
        }
        if changed {
            kit::redecorate();
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        if let Input::Widget { slot, id, value, .. } = input
            && slot == "settings.page"
        {
            if let Some((key, _, _, options)) = SEGMENTED.iter().find(|(key, ..)| id.strip_prefix("seg.") == Some(*key))
                && let Some((chosen, _)) = options.iter().find(|(_, words)| *words == value)
            {
                self.host.set(key, chosen);
                kit::redecorate();
            }
            self.page();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if matches!(event, Event::MessageCreate(_) | Event::MessageUpdate(_))
            && let Some(message) = event.message()
        {
            if let Ok(author) = yapfast_pdk::json::to_value(&message.author) {
                self.learn_view(&author);
            }
            let raw = if message.body_raw.is_empty() { &message.body } else { &message.body_raw };
            // The row itself is decorated after its event, with who it mentions known.
            if self.learn_message(&message.id, raw) && matches!(event, Event::MessageUpdate(_)) {
                kit::redecorate();
            }
        }
        Ok(())
    }
}

yapfast_plugin!(Avatars);
kit::export!(decorate: Avatars);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_who_is_mentioned_from_the_raw_text() {
        let raw = "hi <@111111111111111111> and <@!222222222222222222>, <@&333333333333333333> <#444444444444444444> <@111111111111111111> <@abc>";
        assert_eq!(mentioned(raw), ["111111111111111111", "222222222222222222"]);
        assert!(mentioned("no mentions here").is_empty());
        assert!(mentioned("<@").is_empty());
        assert!(mentioned("<@111111111111111111").is_empty(), "an unclosed mention");
    }

    #[test]
    fn only_discord_pictures_at_a_small_size() {
        assert_eq!(small("https://cdn.discordapp.com/avatars/1/a.png?size=128").as_deref(), Some("https://cdn.discordapp.com/avatars/1/a.png?size=32"));
        assert_eq!(small("https://example.com/a.png"), None);
        assert_eq!(small("discord://avatar/1"), None);
        assert_eq!(default_avatar("175928847299117063").as_deref(), Some("https://cdn.discordapp.com/embed/avatars/2.png"));
        assert_eq!(default_avatar("nope"), None);
    }
}
