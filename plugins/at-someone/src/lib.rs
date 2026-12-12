//! At Someone: `@someone` becomes a mention of a random person.
//!
//! Re-implemented from the behaviour of Equicord's AtSomeone; no code of it is
//! used. Yapfast gives a plugin no member list, so the people to pick from are
//! the ones who spoke in the last messages of the conversation.

use std::collections::BTreeMap;

use kit::Host;
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::event::MessageView;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct Someone {
    host: Host,
    /// Per room: who spoke, with whether they are a bot or the account's own.
    seen: BTreeMap<String, BTreeMap<String, (bool, bool)>>,
    seed: u64,
}

impl Someone {
    fn note(&mut self, message: &MessageView) {
        // The timeline names an author `discord:<snowflake>`, a live event
        // `<snowflake>`; the same person must be one entry, and Discord only
        // pings a snowflake.
        let id = kit::text::discord_id(&message.author.id).unwrap_or(&message.author.id).to_owned();
        let room = self.seen.entry(message.room.clone()).or_default();
        if room.len() < 400 || room.contains_key(&id) {
            room.insert(id, (message.author.bot, message.author.own));
        }
    }

    fn next(&mut self, bound: usize) -> usize {
        // xorshift, seeded from the clock the first time.
        if self.seed == 0 {
            self.seed = kit::now_ms() | 1;
        }
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed % bound.max(1) as u64) as usize
    }

    fn candidates(&self, room: &str) -> Vec<String> {
        let (bots, yourself) = (self.host.boolean("bots"), self.host.boolean("yourself"));
        self.seen
            .get(room)
            .map(|people| {
                people
                    .iter()
                    .filter(|(_, (bot, own))| (bots || !bot) && (yourself || !own))
                    .map(|(id, _)| id.clone())
                    .collect()
            })
            .unwrap_or_default()
    }

    fn history(&mut self, value: Value) {
        let list = value.get("messages").cloned().unwrap_or(value);
        for message in yapfast_pdk::json::from_value::<Vec<MessageView>>(list).unwrap_or_default() {
            self.note(&message);
        }
    }
}

/// `text` with each trigger replaced by a mention the picker returns for it.
pub fn replace(text: &str, trigger: &str, every: bool, mut pick: impl FnMut() -> Option<String>) -> Option<String> {
    if trigger.is_empty() || !text.contains(trigger) {
        return None;
    }
    let mut out = String::new();
    let mut rest = text;
    let mut first: Option<String> = None;
    let mut changed = false;
    while let Some(at) = rest.find(trigger) {
        let after = &rest[at + trigger.len()..];
        // "@someoneelse" is a different word.
        let word_goes_on = after.chars().next().is_some_and(|c| c.is_alphanumeric() || c == '_');
        out.push_str(&rest[..at]);
        if word_goes_on {
            out.push_str(trigger);
        } else {
            let chosen = if every { pick() } else { first.clone().or_else(&mut pick) };
            match chosen {
                Some(id) => {
                    out.push_str(&kit::text::user_mention(&id).unwrap_or_else(|| format!("<@{id}>")));
                    first = Some(id);
                    changed = true;
                }
                None => out.push_str(trigger),
            }
        }
        rest = after;
    }
    out.push_str(rest);
    changed.then_some(out)
}

impl Plugin for Someone {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // Read now, in activate's 2 s, not one by one inside a 16 ms decoration or a 25 ms hook.
        self.host.read_all();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        for (tag, answer) in self.host.absorb(ctx).replies {
            if let (true, HostReturn::Ok(value)) = (tag == "history", answer) {
                self.history(value);
            }
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        match &event {
            Event::RoomSelected(_) => {
                let room = event.room().unwrap_or_default().to_owned();
                if let Some(answer) = self.host.ask(method::MESSAGES_HISTORY, json!({ "room": room, "limit": 100 }), "history") {
                    if let HostReturn::Ok(value) = answer {
                        self.history(value);
                    }
                }
            }
            Event::MessageCreate(_) => {
                if let Some(message) = event.message() {
                    self.note(&message);
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn hook(&mut self, _ctx: &Context<'_>, hook: HookRequest) -> Result<HookOutcome> {
        let Some(draft) = hook.draft().filter(|_| hook.hook == HookKind::MessagePreSend) else {
            return Ok(HookOutcome::unchanged());
        };
        let trigger = self.host.string("trigger");
        if !draft.body.contains(&trigger) {
            return Ok(HookOutcome::unchanged());
        }
        let people = self.candidates(&draft.room);
        let mut picks = Vec::new();
        for _ in 0..people.len().min(1).max(draft.body.matches(&trigger).count()) {
            picks.push(if people.is_empty() { None } else { Some(people[self.next(people.len())].clone()) });
        }
        let mut picks = picks.into_iter();
        let body = replace(&draft.body, &trigger, self.host.boolean("every"), || picks.next().flatten());
        Ok(match body {
            Some(body) => HookOutcome::changed_draft(Draft { body, ..draft.clone() }),
            None => HookOutcome::unchanged(),
        })
    }
}

yapfast_plugin!(Someone);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_trigger_is_replaced() {
        let mut ids = ["1", "2"].into_iter();
        let out = replace("hey @someone and @someone, not @someoneelse", "@someone", true, || ids.next().map(String::from));
        assert_eq!(out.as_deref(), Some("hey <@1> and <@2>, not @someoneelse"));
    }

    #[test]
    fn one_pick_for_all_and_nobody_to_pick() {
        let mut ids = ["1", "2"].into_iter();
        let out = replace("@someone @someone", "@someone", false, || ids.next().map(String::from));
        assert_eq!(out.as_deref(), Some("<@1> <@1>"));
        assert_eq!(replace("@someone", "@someone", true, || None), None);
        assert_eq!(replace("nothing", "@someone", true, || Some("1".into())), None);
    }
}
