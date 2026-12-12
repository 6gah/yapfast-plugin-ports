//! WhoReacted: the avatars of the people who reacted, under a message.
//!
//! A port of Vencord's WhoReacted (GPL-3.0-or-later, Ven, KannaDev, newwares, paige). The original
//! draws up to five avatars beside each reaction's count. Here they go on the reaction chip too
//! (a decoration's `reactions`, host-r20: 16 px round avatars after the count, "+N" after them, the
//! names on hover), or, by choice, in a card under the message (each reaction's emoji, its avatars
//! and "+N"). Reactions come from `discord.reactors` (what the open timeline holds), the people
//! from `discord.reaction_users`, asked of Discord one at a time a quarter second apart, as the
//! original's queue does; the answers are kept per message until a reaction on it changes.

use std::collections::{HashMap, VecDeque};

use kit::message::{Reaction, Reactor, reaction_users, reactors_answer};
use kit::{Decorate, DecorateRequest, Decoration, Host, ReactionChip, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const PUMP: &str = "pump";
/// The gap between two requests to Discord, as the original's queue sleeps.
const GAP_MS: u64 = 250;
/// Messages kept; the oldest go first.
const KEEP: usize = 400;
/// An avatar beside a reaction, as the original draws it (16 px).
const FACE: u32 = 16; // ytheme-ok the original's size

#[derive(Clone, Debug, Default, PartialEq)]
struct Chip {
    /// The emoji as Discord writes it in a request (`name:id`, or the character).
    emoji: String,
    /// What the row shows for it.
    label: String,
    count: u64,
    users: Vec<Reactor>,
}

#[derive(Clone, Debug, Default)]
struct Entry {
    room: String,
    message: String,
    chips: Vec<Chip>,
    /// Too many reactions: nothing is drawn.
    skipped: bool,
}

#[derive(Debug)]
enum Job {
    Reactors { room: String, message: String },
    Users { room: String, message: String, emoji: String },
}

#[derive(Default)]
struct WhoReacted {
    host: Host,
    /// By the message's bare id.
    held: HashMap<String, Entry>,
    order: VecDeque<String>,
    queue: VecDeque<Job>,
    pumping: bool,
    dirty: bool,
    blocked: Vec<String>,
    me: String,
}

fn bare(id: &str) -> &str {
    id.rsplit(':').next().unwrap_or(id)
}

/// The words for a reaction's emoji: the character, or Discord's markup for a custom one
/// (`<:name:id>`), which a plugin's text draws as its picture (host-r20).
fn label_of(key: &str, emoji: &str) -> String {
    match emoji.split_once(':') {
        Some((name, id)) if !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()) => format!("<:{name}:{id}>"),
        _ if !key.is_empty() => key.to_owned(),
        _ => format!(":{emoji}:"),
    }
}

/// "+3" for the people past the avatars, none when they all fit.
pub fn rest(count: u64, shown: usize) -> Option<String> {
    let more = count.saturating_sub(shown as u64);
    (more > 0).then(|| format!("+{more}"))
}

impl WhoReacted {
    fn avatars(&self) -> usize {
        self.host.integer("avatars").clamp(1, 10) as usize
    }

    fn start_pump(&mut self) {
        if !self.pumping && !self.queue.is_empty() {
            self.pumping = true;
            let _ = timers::after(0, PUMP);
        }
    }

    fn remember(&mut self, entry: Entry) {
        let key = bare(&entry.message).to_owned();
        if !self.held.contains_key(&key) {
            self.order.push_back(key.clone());
            while self.order.len() > KEEP {
                if let Some(old) = self.order.pop_front() {
                    self.held.remove(&old);
                }
            }
        }
        self.held.insert(key, entry);
    }

    fn run(&mut self, job: Job) {
        match job {
            Job::Reactors { room, message } => {
                let tag = format!("rx|{room}|{message}");
                if let Some(answer) = self.host.ask("discord.reactors", json!({ "room": room, "message": message }), &tag) {
                    self.reply(&tag, &answer);
                }
            }
            Job::Users { room, message, emoji } => {
                let tag = format!("us|{room}|{message}|{emoji}");
                let limit = (self.avatars() + 8) as u32;
                if let Some(answer) = reaction_users(&room, &message, &emoji).limit(limit).ask(&mut self.host, &tag) {
                    self.reply(&tag, &answer);
                }
            }
        }
    }

    fn reply(&mut self, tag: &str, answer: &HostReturn) {
        let parts: Vec<&str> = tag.splitn(4, '|').collect();
        match parts.as_slice() {
            ["rx", room, message] => {
                let HostReturn::Ok(Value::Array(list)) = answer else { return };
                let most = self.host.integer("most_reactions").clamp(1, 25) as usize;
                let mut entry = Entry { room: (*room).to_owned(), message: (*message).to_owned(), ..Entry::default() };
                if list.len() > most {
                    entry.skipped = true;
                } else {
                    for one in list {
                        let emoji = one["emoji"].as_str().unwrap_or_default().to_owned();
                        if emoji.is_empty() {
                            continue;
                        }
                        let label = label_of(one["key"].as_str().unwrap_or_default(), &emoji);
                        entry.chips.push(Chip { emoji: emoji.clone(), label, count: one["count"].as_u64().unwrap_or(0), users: Vec::new() });
                        self.queue.push_back(Job::Users { room: (*room).to_owned(), message: (*message).to_owned(), emoji });
                    }
                }
                self.remember(entry);
                self.dirty = true;
            }
            ["us", _room, message, emoji] => {
                if let Some(users) = reactors_answer(answer)
                    && let Some(entry) = self.held.get_mut(bare(message))
                    && let Some(chip) = entry.chips.iter_mut().find(|chip| chip.emoji == *emoji)
                {
                    chip.users = users;
                    self.dirty = true;
                }
            }
            _ => {}
        }
        self.start_pump();
    }

    fn forget(&mut self, message: &str) {
        if self.held.remove(bare(message)).is_some() {
            self.order.retain(|one| one != bare(message));
            self.dirty = true;
            self.start_pump();
        }
    }
}

impl Decorate for WhoReacted {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        let key = bare(&request.message).to_owned();
        let Some(entry) = self.held.get(&key).cloned() else {
            // First sight of this message: ask what it holds, once.
            self.remember(Entry { room: request.room.clone(), message: request.message.clone(), ..Entry::default() });
            self.queue.push_back(Job::Reactors { room: request.room, message: request.message });
            self.start_pump();
            return None;
        };
        if entry.skipped || entry.chips.is_empty() {
            return None;
        }
        let shown = self.avatars();
        let hide_blocked = self.host.boolean("hide_blocked");
        let show_own = self.host.boolean("show_own");
        let count_rest = self.host.boolean("show_count");
        let on_chip = self.host.string("place") != "card";
        let mut rows = Vec::new();
        let mut chips = Vec::new();
        for chip in &entry.chips {
            let people: Vec<&Reactor> = chip
                .users
                .iter()
                .filter(|one| !(hide_blocked && self.blocked.iter().any(|b| bare(b) == bare(&one.id))))
                .filter(|one| show_own || bare(&one.id) != bare(&self.me))
                .collect();
            if people.is_empty() {
                continue;
            }
            if on_chip {
                let mut on = ReactionChip::new(&chip.emoji);
                for one in people.iter().take(shown) {
                    on = on.avatar(&one.avatar);
                }
                if count_rest && let Some(more) = rest(chip.count, people.len().min(shown)) {
                    on = on.text(&more);
                }
                chips.push(on.tooltip(&names(&people, shown, chip.count)));
                continue;
            }
            let mut cells = vec![ui::text(&chip.label)];
            for one in people.iter().take(shown) {
                let name = if one.name.is_empty() { one.username.clone() } else { one.name.clone() };
                if one.avatar.starts_with("https://") {
                    // Vencord's avatars in a reaction are 16 px; the host takes 8 to 512.
                    let mut face = json!({ "kind": "image", "src": one.avatar, "text": name, "round": true, "width": FACE, "height": FACE }); // ytheme-ok the original's 16 px avatar
                    face = ui::tip(face, &name);
                    cells.push(face);
                } else {
                    cells.push(ui::tip(ui::muted(&name.chars().take(1).collect::<String>()), &name));
                }
            }
            if count_rest && let Some(more) = rest(chip.count, people.len().min(shown)) {
                cells.push(ui::muted(&more));
            }
            rows.push(ui::row(cells));
        }
        if on_chip {
            return Decoration { reactions: chips, ..Decoration::default() }.into_answer();
        }
        if rows.is_empty() {
            return None;
        }
        Decoration::card(ui::tree(rows)).into_answer()
    }
}

/// "Ada, Bob and 3 others": the people drawn, then how many more reacted.
fn names(people: &[&Reactor], shown: usize, count: u64) -> String {
    let drawn: Vec<&str> = people
        .iter()
        .take(shown)
        .map(|one| if one.name.is_empty() { one.username.as_str() } else { one.name.as_str() })
        .collect();
    let more = count.saturating_sub(drawn.len() as u64);
    match (drawn.len(), more) {
        (0, _) => String::new(),
        (_, 0) if drawn.len() == 1 => drawn[0].to_owned(),
        (_, 0) => format!("{} and {}", drawn[..drawn.len() - 1].join(", "), drawn[drawn.len() - 1]),
        (_, 1) => format!("{} and 1 other", drawn.join(", ")),
        (_, more) => format!("{} and {more} others", drawn.join(", ")),
    }
}

impl Plugin for WhoReacted {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        if let Some(answer) = self.host.ask("account.me", json!({}), "me") {
            self.me = answer_id(&answer);
        }
        if let Some(answer) = self.host.ask("people.blocked", json!({}), "blocked") {
            self.read_blocked(&answer);
        }
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        for (tag, answer) in &answers.replies {
            match tag.as_str() {
                "me" => self.me = answer_id(answer),
                "blocked" => self.read_blocked(answer),
                _ => self.reply(tag, answer),
            }
        }
        if answers.touched() {
            self.held.clear();
            self.order.clear();
            self.queue.clear();
            kit::redecorate();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if matches!(event.kind().as_str(), "reaction_add" | "reaction_remove")
            && let Some(reaction) = Reaction::read(&event.payload())
        {
            self.forget(&reaction.message);
            if self.dirty {
                self.dirty = false;
                kit::redecorate();
            }
        }
        Ok(())
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag != PUMP {
            return Ok(());
        }
        if let Some(job) = self.queue.pop_front() {
            self.run(job);
        }
        if self.dirty {
            self.dirty = false;
            kit::redecorate();
        }
        if self.queue.is_empty() {
            self.pumping = false;
        } else {
            let _ = timers::after(GAP_MS, PUMP);
        }
        Ok(())
    }
}

impl WhoReacted {
    fn read_blocked(&mut self, answer: &HostReturn) {
        if let HostReturn::Ok(Value::Array(list)) = answer {
            self.blocked = list.iter().filter_map(|one| one["id"].as_str().map(str::to_owned)).collect();
        }
    }
}

fn answer_id(answer: &HostReturn) -> String {
    match answer {
        HostReturn::Ok(value) => value["id"].as_str().unwrap_or_default().to_owned(),
        _ => String::new(),
    }
}

yapfast_plugin!(WhoReacted);
kit::export!(decorate: WhoReacted);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_parses() {
        let manifest: Value = yapfast_pdk::json::from_str(MANIFEST).expect("the manifest is JSON");
        assert_eq!(manifest["settings"].as_array().unwrap().len(), 6);
    }

    #[test]
    fn the_rest_is_counted() {
        assert_eq!(rest(8, 5).as_deref(), Some("+3"));
        assert_eq!(rest(5, 5), None);
        assert_eq!(rest(2, 2), None);
    }

    #[test]
    fn emoji_labels() {
        assert_eq!(label_of("🔥", "🔥"), "🔥");
        assert_eq!(label_of("", "kekw:123"), "<:kekw:123>");
        assert_eq!(bare("d:42"), "42");
    }

    #[test]
    fn hover_names_the_rest() {
        let ada = Reactor { id: "1".into(), name: "Ada".into(), ..Reactor::default() };
        let bob = Reactor { id: "2".into(), name: String::new(), username: "bob".into(), ..Reactor::default() };
        assert_eq!(names(&[&ada], 5, 1), "Ada");
        assert_eq!(names(&[&ada, &bob], 5, 2), "Ada and bob");
        assert_eq!(names(&[&ada, &bob], 5, 3), "Ada, bob and 1 other");
        assert_eq!(names(&[&ada, &bob], 1, 5), "Ada and 4 others");
        assert_eq!(names(&[], 5, 5), "");
    }
}
