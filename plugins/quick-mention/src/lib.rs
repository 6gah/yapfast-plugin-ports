//! Quick Mention: a hover bar button that writes the author's mention into
//! the composer.
//!
//! Re-implemented from the behaviour of Vencord's QuickMention (GPL-3.0); no
//! code of it is used. The button only knows its message, so the author comes
//! from the messages this instance has seen, and otherwise from `messages.get`.

use std::collections::HashMap;

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::event::MessageView;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// Messages remembered for their authors, the newest kept.
const REMEMBERED: usize = 500;

#[derive(Default)]
struct QuickMention {
    host: Host,
    room: String,
    seen: HashMap<String, MessageView>,
    order: Vec<String>,
    /// A quote waiting for the draft to be read, by room.
    pending: HashMap<String, String>,
}

/// `text` as it must be written after `draft`: a quote starts its own line.
pub fn after_draft(draft: &str, text: &str) -> String {
    if draft.is_empty() || draft.ends_with('\n') { text.to_owned() } else { format!("\n{text}") }
}

/// The id a message is named by, whatever prefix the window gave it.
pub fn bare(id: &str) -> &str {
    id.strip_prefix("e:").or_else(|| id.strip_prefix("t:")).unwrap_or(id)
}

/// What goes in the composer for `message`.
pub fn text_for(message: &MessageView, format: &str, space: bool) -> String {
    let name = format!("@{}", message.author.display_name.as_deref().unwrap_or(&message.author.name));
    // The author's id is Yapfast's (`discord:<snowflake>` from the timeline);
    // Discord only pings `<@snowflake>`, so never send the id as it came.
    let mention = kit::text::user_mention(&message.author.id).unwrap_or_else(|| name.clone());
    let mut out = match format {
        "name" => name,
        "quote" => {
            let quoted: Vec<String> = message.body.lines().take(4).map(|line| format!("> {line}")).collect();
            format!("{}\n{mention}", quoted.join("\n"))
        }
        _ => mention,
    };
    if space {
        out.push(' ');
    }
    out
}

impl QuickMention {
    fn remember(&mut self, message: MessageView) {
        let id = message.id.clone();
        if self.seen.insert(id.clone(), message).is_none() {
            self.order.push(id);
            if self.order.len() > REMEMBERED {
                let old = self.order.remove(0);
                self.seen.remove(&old);
            }
        }
    }

    fn draw(&self) {
        if self.host.boolean("button") {
            ui::set_slot("message.actions", ui::tree([ui::row([ui::icon_button("mention", "at", "Quick Mention")])]));
        } else {
            ui::clear_slot("message.actions");
        }
    }

    fn mention(&mut self, message: &MessageView) {
        if message.author.own && self.host.boolean("skip_self") {
            return;
        }
        let text = text_for(message, &self.host.string("format"), self.host.boolean("space"));
        let room = if message.room.is_empty() { self.room.clone() } else { message.room.clone() };
        if self.host.boolean("reply") {
            kit::post(method::DISCORD_START_REPLY, json!({ "room": room, "message": message.id }));
        }
        if self.host.string("format") == "quote" {
            // The quote's `>` only quotes at the start of a line: read the
            // draft first and begin on a new line when it has text already.
            self.pending.insert(room.clone(), text.clone());
            self.ask(method::COMPOSER_GET_DRAFT, json!({ "room": room }), &format!("draft:{room}"));
            return;
        }
        kit::post(method::COMPOSER_INSERT, json!({ "room": room, "text": text }));
    }

    fn clicked(&mut self, subject: &str) {
        let id = bare(subject).to_owned();
        if let Some(message) = self.seen.get(&id).cloned() {
            self.mention(&message);
            return;
        }
        let room = self.room.clone();
        self.ask(method::MESSAGES_GET, json!({ "room": room, "message": id }), "get");
    }
}

impl QuickMention {
    /// A call whose answer may come now or in a later batch; either way it
    /// reaches [`Self::reply`].
    fn ask(&mut self, method: &str, payload: impl serde::Serialize, tag: &str) {
        if let Some(answer) = self.host.ask(method, payload, tag) {
            self.reply(tag.to_owned(), answer);
        }
    }

    fn reply(&mut self, tag: String, answer: HostReturn) {
        match (tag.as_str(), answer) {
            ("get", HostReturn::Ok(value)) => {
                if let Ok(message) = yapfast_pdk::json::from_value::<MessageView>(value) {
                    self.remember(message.clone());
                    self.mention(&message);
                }
            }
            ("history", HostReturn::Ok(Value::Array(messages))) => {
                for message in messages {
                    if let Ok(message) = yapfast_pdk::json::from_value::<MessageView>(message) {
                        self.remember(message);
                    }
                }
            }
            (tag, answer) if tag.starts_with("draft:") => {
                let room = tag["draft:".len()..].to_owned();
                if let Some(text) = self.pending.remove(&room) {
                    let draft = match answer {
                        HostReturn::Ok(Value::String(draft)) => draft,
                        _ => String::new(),
                    };
                    kit::post(method::COMPOSER_INSERT, json!({ "room": room, "text": after_draft(&draft, &text) }));
                }
            }
            (tag, other) => log::warn(format!("{tag}: {other:?}")),
        }
    }
}

impl Plugin for QuickMention {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.draw();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            self.draw();
        }
        for (tag, answer) in answers.replies {
            self.reply(tag, answer);
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        match &event {
            Event::RoomSelected(_) => {
                self.room = event.room().unwrap_or_default().to_owned();
                let room = self.room.clone();
                self.ask(method::MESSAGES_HISTORY, json!({ "room": room, "limit": 100 }), "history");
            }
            Event::MessageCreate(_) => {
                if let Some(message) = event.message() {
                    self.remember(message);
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Widget { id, subject, .. } if id == "mention" => self.clicked(&subject),
            Input::Menu { action, target } if action == "mention" => self.clicked(&target),
            _ => {}
        }
    }
}

yapfast_plugin!(QuickMention);

#[cfg(test)]
mod tests {
    use super::*;

    fn message() -> MessageView {
        yapfast_pdk::json::from_value(json!({
            "id": "9", "room": "discord:1:2", "body": "hello\nthere",
            "author": { "id": "discord:1206166457415639041", "name": "ada", "display_name": "Ada" }, "at": 0
        }))
        .unwrap()
    }

    #[test]
    fn formats() {
        assert_eq!(text_for(&message(), "mention", true), "<@1206166457415639041> ", "Discord's wire form, never the discord: id");
        assert_eq!(text_for(&message(), "name", false), "@Ada");
        assert_eq!(text_for(&message(), "quote", false), "> hello\n> there\n<@1206166457415639041>");
        assert_eq!(bare("e:123"), "123");
        assert_eq!(after_draft("", "> a"), "> a");
        assert_eq!(after_draft("hi", "> a"), "\n> a");
        assert_eq!(after_draft("hi\n", "> a"), "> a");
    }
}
