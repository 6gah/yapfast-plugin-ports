//! Better Plus Reacts: `+:emoji:` reacts to the last message instead of
//! being sent, `++:emoji:` to the one before it, and so on.
//!
//! Re-implemented from the behaviour of Equicord's BetterPlusReacts (GPL-3.0);
//! no code of it is used. The messages counted are the ones this plugin has
//! been told of in each conversation, newest last.

use std::collections::HashMap;

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::event::MessageView;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const KEPT: usize = 60;

#[derive(Default)]
struct Plus {
    host: Host,
    /// room -> (message id, whether it is mine), oldest first.
    recent: HashMap<String, Vec<(String, bool)>>,
}

/// How many pluses, and the emoji as `messages.react` wants it: a character,
/// `name:id`, or `:name:` as the composer shows a picked custom emoji (the host
/// finds the emoji by name).
pub fn parse(body: &str) -> Option<(usize, String)> {
    let body = body.trim();
    let pluses = body.bytes().take_while(|b| *b == b'+').count();
    if pluses == 0 {
        return None;
    }
    let rest = body[pluses..].trim();
    if rest.starts_with('<') {
        let emoji = yapfast_pdk::discord::Emoji::parse(rest).filter(|emoji| emoji.id.is_some())?;
        return Some((pluses, emoji.key));
    }
    if let Some(name) = rest.strip_prefix(':').and_then(|r| r.strip_suffix(':')) {
        let valid = (2..=32).contains(&name.len()) && name.chars().all(|c| c.is_alphanumeric() || c == '_');
        return valid.then(|| (pluses, rest.to_owned()));
    }
    let single = !rest.is_empty()
        && rest.chars().count() <= 8
        && rest.chars().all(|c| !c.is_ascii() || c == '\u{2764}')
        && !rest.chars().any(char::is_whitespace);
    single.then(|| (pluses, rest.to_owned()))
}

impl Plus {
    fn note(&mut self, room: &str, id: &str, own: bool) {
        let list = self.recent.entry(room.to_owned()).or_default();
        if !list.iter().any(|(known, _)| known == id) {
            list.push((id.to_owned(), own));
            if list.len() > KEPT {
                list.remove(0);
            }
        }
    }

    fn ask(&mut self, method: &str, payload: impl serde::Serialize, tag: &str) {
        if let Some(answer) = self.host.ask(method, payload, tag) {
            self.reply(tag.to_owned(), answer);
        }
    }

    fn reply(&mut self, tag: String, answer: HostReturn) {
        if let Some(room) = tag.strip_prefix("history:")
            && let HostReturn::Ok(Value::Array(messages)) = answer
        {
            let mut seen = Vec::new();
            for message in messages {
                if let Ok(message) = yapfast_pdk::json::from_value::<MessageView>(message) {
                    seen.push((message.id, message.author.own));
                }
            }
            let list = self.recent.entry(room.to_owned()).or_default();
            for (id, own) in seen.into_iter().rev() {
                if !list.iter().any(|(known, _)| *known == id) {
                    list.insert(0, (id, own));
                }
            }
            let over = list.len().saturating_sub(KEPT);
            list.drain(..over);
        }
    }
}

impl Plugin for Plus {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // A hook has 25 ms: the settings it reads are read now.
        self.host.read_all();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        for (tag, answer) in self.host.absorb(ctx).replies {
            self.reply(tag, answer);
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        match &event {
            Event::RoomSelected(_) => {
                let room = event.room().unwrap_or_default().to_owned();
                self.ask(method::MESSAGES_HISTORY, json!({ "room": room, "limit": 50 }), &format!("history:{room}"));
            }
            Event::MessageCreate(_) => {
                if let Some(message) = event.message() {
                    self.note(&message.room, &message.id, message.author.own);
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
        let Some((pluses, emoji)) = parse(&draft.body) else {
            return Ok(HookOutcome::unchanged());
        };
        let own = self.host.boolean("own");
        let candidates: Vec<&(String, bool)> = self
            .recent
            .get(&draft.room)
            .map(|list| list.iter().filter(|(_, mine)| own || !mine).collect())
            .unwrap_or_default();
        if pluses > self.host.integer("most").max(1) as usize || pluses > candidates.len() {
            return Ok(HookOutcome::block("Nothing that far up to react to"));
        }
        let target = candidates[candidates.len() - pluses].0.clone();
        kit::post(method::MESSAGES_REACT, json!({ "room": draft.room, "message": target, "emoji": emoji, "add": true }));
        if self.host.boolean("say") {
            ui::toast(&format!("Reacted {} to the message {} up", emoji.trim_matches(':').split(':').next().unwrap_or(&emoji), pluses));
        }
        Ok(HookOutcome::block("Reacted instead of sending"))
    }
}

yapfast_plugin!(Plus);

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn pluses_and_emoji() {
        assert_eq!(parse("+😀"), Some((1, "😀".into())));
        assert_eq!(parse("+++ <:cat:123456>"), Some((3, "cat:123456".into())));
        assert_eq!(parse("+<a:dance:99>"), Some((1, "dance:99".into())));
        assert_eq!(parse("+:cat:"), Some((1, ":cat:".into())));
        assert_eq!(parse("+cat:99"), None);
        assert_eq!(parse("+1"), None);
        assert_eq!(parse("+ hello"), None);
        assert_eq!(parse("😀"), None);
        assert_eq!(parse("++ 😀 😀"), None);
    }
}
