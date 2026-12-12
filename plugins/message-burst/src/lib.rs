//! Message Burst: a quick follow-up joins your last message.
//!
//! Re-implemented from the behaviour of Equicord's MessageBurst; no code of it
//! is used. The plugin watches each conversation's last message; when it is the
//! person's own, young enough, and still the last one, a new draft is blocked
//! and edited into it.

use std::collections::HashMap;

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::json;
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// The settings page: captions over the manifest form, as the original groups them.
const SECTIONS: &[(&str, &[&str])] = &[("Merging", &["window", "separator", "attachments", "replies", "toast"]), ("Where", &["dms", "servers"])];

const LIMIT: usize = 2000;

#[derive(Clone, Debug)]
struct Last {
    id: String,
    own: bool,
    body: String,
    at: u64,
    files: bool,
}

/// An edit sent from the hook whose answer came later: the text it carried,
/// sent as a message of its own if the edit fails.
struct Merge {
    room: String,
    text: String,
}

#[derive(Default)]
struct Burst {
    host: Host,
    last: HashMap<String, Last>,
    merges: HashMap<String, Merge>,
    next: u64,
}

/// The two bodies joined, if the result still fits in a message.
pub fn joined(old: &str, new: &str, separator: &str) -> Option<String> {
    let glue = match separator {
        "space" => " ",
        "blank" => "\n\n",
        _ => "\n",
    };
    let both = format!("{old}{glue}{new}");
    (both.chars().count() <= LIMIT).then_some(both)
}

/// Whether a typed draft holds a `@Name` or a `:emoji:` the host only turns into Discord's
/// `<@id>` / `<:name:id>` when it SENDS: `messages.edit` sends text raw, so merging such a
/// draft would leave the words in the message instead of a mention or an emoji.
pub fn needs_wiring(body: &str) -> bool {
    let chars: Vec<char> = body.chars().collect();
    for (i, c) in chars.iter().enumerate() {
        let start = i == 0 || !(chars[i - 1].is_alphanumeric() || chars[i - 1] == '<');
        if *c == '@' && start {
            let word: String = chars[i + 1..].iter().take_while(|c| c.is_alphanumeric() || **c == '_').collect();
            if !word.is_empty() && word != "everyone" && word != "here" && word != "silent" {
                return true;
            }
        }
        if *c == ':' && start {
            let word: String = chars[i + 1..].iter().take_while(|c| c.is_alphanumeric() || **c == '_').collect();
            if word.len() >= 2 && chars.get(i + 1 + word.chars().count()) == Some(&':') {
                return true;
            }
        }
    }
    false
}

impl Burst {
    /// Reads the settings now, outside a send, so the hook finds them kept: a
    /// hook has a few milliseconds and each read is a call.
    fn warm(&self) {
        let _ = (
            self.host.integer("window"),
            self.host.string("separator"),
            self.host.boolean("replies"),
            self.host.boolean("dms"),
            self.host.boolean("servers"),
            self.host.boolean("toast"),
            self.host.boolean("attachments"),
        );
    }

    fn remember(&mut self, message: &yapfast_pdk::event::MessageView) {
        if message.author.own {
            self.warm();
        }
        if self.last.len() > 200 && !self.last.contains_key(&message.room) {
            self.last.clear();
        }
        self.last.insert(
            message.room.clone(),
            Last {
                id: message.id.clone(),
                own: message.author.own,
                body: message.body.clone(),
                at: message.at,
                files: !message.attachments.is_empty(),
            },
        );
    }
}

impl Plugin for Burst {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        kit::form::show(None, SECTIONS);
        // Read now, in activate's 2 s, not one by one inside a 16 ms decoration or a 25 ms hook.
        self.host.read_all();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        for (tag, answer) in self.host.absorb(ctx).replies {
            let Some(merge) = self.merges.remove(&tag) else { continue };
            if let HostReturn::Ok(_) = answer {
                continue;
            }
            // The edit failed after the send was blocked: the text goes out as a
            // message of its own instead of being lost.
            kit::post(method::MESSAGES_SEND, json!({ "room": merge.room, "body": merge.text }));
            ui::toast("Couldn't add to your last message, so it was sent on its own");
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        match &event {
            Event::MessageCreate(_) => {
                if let Some(message) = event.message() {
                    self.remember(&message);
                }
            }
            Event::MessageUpdate(_) => {
                if let Some(message) = event.message() {
                    if let Some(last) = self.last.get_mut(&message.room).filter(|last| last.id == message.id) {
                        last.body = message.body.clone();
                    }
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
        // The cheap tests first: most sends have no young message of theirs before them.
        if !draft.attachments.is_empty() || draft.body.trim().is_empty() || !self.last.get(&draft.room).is_some_and(|last| last.own) {
            return Ok(HookOutcome::unchanged());
        }
        let dm = kit::text::is_dm(&draft.room);
        if (dm && !self.host.boolean("dms"))
            || (!dm && !self.host.boolean("servers"))
            || !draft.attachments.is_empty()
            || draft.body.trim().is_empty()
            || (draft.reply_to.is_some() && !self.host.boolean("replies"))
        {
            return Ok(HookOutcome::unchanged());
        }
        if needs_wiring(&draft.body) {
            return Ok(HookOutcome::unchanged());
        }
        let Some(last) = self.last.get(&draft.room).filter(|last| last.own).cloned() else {
            return Ok(HookOutcome::unchanged());
        };
        if last.files && !self.host.boolean("attachments") {
            return Ok(HookOutcome::unchanged());
        }
        let window = self.host.integer("window").max(1) as u64 * 1000;
        if kit::now_ms().saturating_sub(last.at) > window {
            return Ok(HookOutcome::unchanged());
        }
        let Some(body) = joined(&last.body, &draft.body, &self.host.string("separator")) else {
            return Ok(HookOutcome::unchanged());
        };
        self.next += 1;
        let tag = format!("merge:{}", self.next);
        match self.host.ask(method::MESSAGES_EDIT, json!({ "room": draft.room, "message": last.id, "body": body }), &tag) {
            // Refused at once (the rate limit, or the edit not allowed): the
            // message goes out as it is.
            Some(HostReturn::Error { .. } | HostReturn::Denied { .. }) => return Ok(HookOutcome::unchanged()),
            Some(_) => {}
            None => {
                self.merges.insert(tag, Merge { room: draft.room.clone(), text: draft.body.clone() });
            }
        }
        if let Some(kept) = self.last.get_mut(&draft.room) {
            kept.body = body;
            kept.at = kit::now_ms();
        }
        if self.host.boolean("toast") {
            ui::toast("Added to your last message");
        }
        Ok(HookOutcome::block("Added to your last message"))
    }
}

yapfast_plugin!(Burst);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joining_and_the_length_limit() {
        assert_eq!(joined("a", "b", "newline").as_deref(), Some("a\nb"));
        assert_eq!(joined("a", "b", "space").as_deref(), Some("a b"));
        assert_eq!(joined("a", "b", "blank").as_deref(), Some("a\n\nb"));
        assert_eq!(joined(&"x".repeat(1999), "yy", "space"), None);
    }

    #[test]
    fn typed_mentions_and_emoji_are_not_merged() {
        assert!(needs_wiring("hi @Marcus") && needs_wiring("look :cat:") && needs_wiring("@Bob"));
        assert!(!needs_wiring("mail a@b.c at 12:30:45 @everyone @here") && !needs_wiring("<@123> <:a:456>"));
    }

    #[test]
    fn every_setting_has_a_section() {
        assert!(kit::form::missing(MANIFEST, SECTIONS).iter().all(|key| key == "after_send"), "{:?}", kit::form::missing(MANIFEST, SECTIONS));
    }
}
