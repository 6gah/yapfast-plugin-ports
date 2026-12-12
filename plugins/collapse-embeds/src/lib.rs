//! Collapse Embeds: a button under a message that folds its embeds, and its
//! attachments, into one muted line.
//!
//! Re-implemented from the behaviour of BetterDiscord's CollapseEmbeds
//! (Zerthox, GPL-3.0); no code of it is used. A folded message is a decoration
//! that says `hide_embeds` and `hide_media`, and the line it draws names what
//! is folded. A decoration is answered at once and doesn't know what a message
//! carries, so this plugin keeps a note of the embeds and files of the
//! messages it saw arrive or read with `messages.history`; one it doesn't know
//! is asked for, and shows its button when Yapfast asks about the row again.

use std::collections::{HashMap, HashSet};

use kit::message::{Embed, FLAG_SUPPRESS_EMBEDS};
use kit::{Decorate, DecorateRequest, Decoration, Host, form, text, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::event::MessageView;
use yapfast_pdk::json::{self, Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// Most messages whose contents are noted, and most states kept.
const NOTED: usize = 3000;
/// The least time between saves of refreshed stamps.
const SAVE_EVERY_MS: u64 = 60_000;
const STATES: usize = 20_000;
const DAY_MS: u64 = 86_400_000;

/// The manifest's settings, in sections.
pub const SECTIONS: &[(&str, &[&str])] = &[
    ("Collapsing", &["collapse_by_default", "embeds", "attachments", "names"]),
    ("Remembering", &["save_states", "save_days"]),
];

/// What one message carries, as the button needs it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Contents {
    /// One word per embed: its site, author, title or address.
    pub embeds: Vec<String>,
    /// One name per file.
    pub files: Vec<String>,
}

/// A message's contents from what Yapfast says of it. Embeds Discord flagged
/// as suppressed are not drawn by Yapfast and are left out.
pub fn contents(message: &MessageView) -> Contents {
    let embeds = if message.flags & FLAG_SUPPRESS_EMBEDS != 0 {
        Vec::new()
    } else {
        message
            .embeds
            .iter()
            .filter_map(|embed| json::from_value::<Embed>(embed.clone()).ok())
            .map(|embed| label(&embed))
            .collect()
    };
    Contents { embeds, files: message.attachments.iter().map(|file| file.name.clone()).collect() }
}

/// What an embed is called on a folded line: as the original, its provider,
/// else its author, else its title, else the host of its address.
pub fn label(embed: &Embed) -> String {
    [embed.provider_name(), embed.author_name(), embed.title.clone()]
        .into_iter()
        .find(|words| !words.trim().is_empty())
        .or_else(|| host_of(&embed.url))
        .unwrap_or_else(|| "Embed".to_owned())
}

/// The host of an address, `example.com` of `https://example.com/a?b`.
pub fn host_of(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    (!host.is_empty()).then(|| host.to_owned())
}

/// One state kept for a message and a kind: open or folded, and when seen.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct State {
    shown: bool,
    seen: u64,
}

/// A message's state key: `e:`/`a:` and the digits of its id.
pub fn key(kind: char, id: &str) -> String {
    format!("{kind}:{}", text::discord_id(id).unwrap_or(id))
}

#[derive(Default)]
struct Collapse {
    host: Host,
    states: Option<HashMap<String, State>>,
    noted: HashMap<String, Contents>,
    order: Vec<String>,
    /// Messages asked for, so each is asked once.
    asked: HashSet<String>,
    now: u64,
    /// A seen stamp was refreshed and not yet saved.
    dirty: bool,
    /// When the states were last saved.
    saved_at: u64,
}

impl Collapse {
    fn states(&mut self) -> &mut HashMap<String, State> {
        if self.states.is_none() {
            self.states = Some(self.host.get("states").unwrap_or_default());
        }
        self.states.as_mut().expect("loaded above")
    }

    /// Whether the kind of a message is open: its kept state, else the setting.
    fn shown(&mut self, kind: char, id: &str) -> bool {
        let by_default = !self.host.boolean("collapse_by_default");
        if !self.host.boolean("save_states") {
            return by_default;
        }
        let (key, now) = (key(kind, id), self.now);
        let kept = self.states().get_mut(&key).map(|state| {
            let changed = state.seen != now;
            state.seen = now;
            (state.shown, changed)
        });
        match kept {
            Some((shown, changed)) => {
                self.dirty |= changed;
                shown
            }
            None => by_default,
        }
    }

    fn toggle(&mut self, kind: char, id: &str) {
        let shown = !self.shown(kind, id);
        self.now = kit::now_ms();
        if self.host.boolean("save_states") {
            let (key, seen) = (key(kind, id), self.now);
            let states = self.states();
            states.insert(key, State { shown, seen });
            if states.len() > STATES {
                let mut oldest: Vec<(u64, String)> = states.iter().map(|(key, state)| (state.seen, key.clone())).collect();
                oldest.sort();
                for (_, key) in oldest.into_iter().take(states.len() - STATES) {
                    states.remove(&key);
                }
            }
            self.save();
        } else {
            // Nothing is kept: remember it for this run only.
            let (key, seen) = (key(kind, id), self.now);
            self.states().insert(key, State { shown, seen });
        }
        kit::redecorate();
    }

    fn save(&mut self) {
        let states = self.states().clone();
        self.host.put("states", &states);
        self.dirty = false;
        self.saved_at = self.now;
    }

    /// Saves refreshed stamps, at most once a minute.
    fn flush(&mut self) {
        if self.dirty && self.now.saturating_sub(self.saved_at) >= SAVE_EVERY_MS {
            self.save();
        }
    }

    /// Forgets the states not seen for the save duration, as the original does
    /// on start and stop.
    fn cleanup(&mut self) {
        let oldest = self.now.saturating_sub(self.host.integer("save_days").max(0) as u64 * DAY_MS);
        let before = self.states().len();
        self.states().retain(|_, state| state.seen >= oldest);
        if self.states().len() != before {
            self.save();
        }
    }

    fn note(&mut self, message: &MessageView) {
        let Some(id) = text::discord_id(&message.id).map(str::to_owned) else { return };
        let seen = contents(message);
        if self.noted.insert(id.clone(), seen).is_none() {
            self.order.push(id);
            if self.order.len() > NOTED {
                let old = self.order.remove(0);
                self.noted.remove(&old);
            }
        }
    }

    fn ask(&mut self, method: &str, payload: Value, tag: &str) {
        if let Some(answer) = self.host.ask(method, payload, tag) {
            self.reply(tag, answer);
        }
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        let HostReturn::Ok(value) = answer else { return };
        if tag == "history" {
            for message in value.as_array().cloned().unwrap_or_default() {
                if let Ok(message) = json::from_value::<MessageView>(message) {
                    self.asked.insert(message.id.clone());
                    self.note(&message);
                }
            }
        } else if tag.starts_with("get:")
            && let Ok(message) = json::from_value::<MessageView>(value)
        {
            self.note(&message);
        }
    }

    fn page(&self) {
        form::show(Some("Adds a button under messages with embeds or attachments that folds them into one line."), SECTIONS);
    }
}

/// The folded or open control of one kind: Yapfast's own icon button, an eye
/// to open what is folded and a crossed eye to fold what is open, with its
/// words as the tooltip.
fn control(id: &str, shown: bool, what: &str) -> Value {
    let (icon, words) = if shown { ("eye-off", format!("Collapse {what}")) } else { ("eye", format!("Show {what}")) };
    ui::tip(ui::icon_button(id, icon, &words), &words)
}

impl Decorate for Collapse {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        self.now = kit::now_ms();
        self.flush();
        if self.asked.len() > 2 * NOTED {
            // A cleared id is asked again at most once.
            self.asked.clear();
        }
        let id = text::discord_id(&request.message).unwrap_or(&request.message).to_owned();
        if !self.noted.contains_key(&id) && self.asked.insert(id.clone()) {
            // The open conversation's answer comes at once; another's later.
            let payload = json!({ "room": request.room, "message": id });
            self.ask(method::MESSAGES_GET, payload, &format!("get:{id}"));
        }
        let held = self.noted.get(&id).cloned()?;
        let embeds = self.host.boolean("embeds") && !held.embeds.is_empty();
        let files = self.host.boolean("attachments") && (!held.files.is_empty() || !request.stickers.is_empty());
        if !embeds && !files {
            return None;
        }
        let names = self.host.boolean("names");
        let mut answer = Decoration::default();
        let mut cells = Vec::new();
        if embeds {
            let shown = self.shown('e', &id);
            cells.push(control("embeds", shown, if held.embeds.len() == 1 { "embed" } else { "embeds" }));
            if !shown {
                answer.hide_embeds = true;
                cells.push(ui::muted(&if names { held.embeds.join(", ") } else { count(held.embeds.len(), "embed") }));
            }
        }
        if files {
            let shown = self.shown('a', &id);
            cells.push(control("files", shown, "attachments"));
            if !shown {
                answer.hide_media = true;
                let mut names_of = held.files.clone();
                if !request.stickers.is_empty() {
                    names_of.push(count(request.stickers.len(), "sticker"));
                }
                cells.push(ui::muted(&if names { names_of.join(", ") } else { count(names_of.len(), "attachment") }));
            }
        }
        answer.tree = Some(ui::tree([ui::row(cells)]));
        answer.into_answer()
    }
}

fn count(n: usize, noun: &str) -> String {
    if n == 1 { format!("1 {noun}") } else { format!("{n} {noun}s") }
}

impl Plugin for Collapse {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // A decoration has 16 ms: what it reads is read now.
        self.host.read_all();
        self.now = kit::now_ms();
        self.states();
        self.cleanup();
        self.page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let late = !answers.replies.is_empty();
        let touched = answers.touched();
        let answers_days = answers.settings.iter().any(|key| key == "save_days");
        for (tag, answer) in answers.replies {
            self.reply(&tag, answer);
        }
        if answers_days {
            self.now = kit::now_ms();
            self.cleanup();
        }
        if touched || late {
            kit::redecorate();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        match &event {
            Event::RoomSelected(_) => {
                let room = event.room().unwrap_or_default().to_owned();
                self.ask(method::MESSAGES_HISTORY, json!({ "room": room, "limit": 100 }), "history");
            }
            Event::MessageCreate(_) | Event::MessageUpdate(_) => {
                if let Some(message) = event.message() {
                    self.note(&message);
                    if matches!(event, Event::MessageUpdate(_)) {
                        kit::redecorate();
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        if let Input::Widget { id, subject, .. } = input {
            match id.as_str() {
                "embeds" => self.toggle('e', &subject),
                "files" => self.toggle('a', &subject),
                _ => {}
            }
        }
    }
}

yapfast_plugin!(Collapse);
kit::export!(decorate: Collapse);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_is_in_a_section() {
        assert!(form::missing(MANIFEST, SECTIONS).is_empty());
    }

    #[test]
    fn an_embed_is_named_as_the_original_names_it() {
        let embed = |value: Value| json::from_value::<Embed>(value).unwrap();
        assert_eq!(label(&embed(json!({ "provider": "YouTube", "title": "x" }))), "YouTube");
        assert_eq!(label(&embed(json!({ "author": { "name": "Ada" }, "title": "x" }))), "Ada");
        assert_eq!(label(&embed(json!({ "title": "A title" }))), "A title");
        assert_eq!(label(&embed(json!({ "url": "https://example.com/a?b=1" }))), "example.com");
        assert_eq!(label(&Embed::default()), "Embed");
    }

    #[test]
    fn keys_are_the_digits() {
        assert_eq!(key('e', "d:123456789012345678"), "e:123456789012345678");
        assert_eq!(key('a', "123456789012345678"), "a:123456789012345678");
    }
}
