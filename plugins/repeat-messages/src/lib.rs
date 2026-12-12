//! Repeat Messages: "Repeat" and "Repeat as reply" on a message's menu.
//!
//! Re-implemented from the behaviour of Equicord's RepeatMessages (GPL-3.0); no
//! code of it is used. The menu hands over a message id, which is read with
//! `messages.get` in the conversation that is open.

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::event::MessageView;
use yapfast_pdk::json::json;
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct Repeat {
    host: Host,
    room: String,
}

/// What a repeat says: the text, then the attachments' names if wanted.
pub fn repeated(message: &MessageView, list_attachments: bool) -> String {
    // The timeline's `body` reads `@Name`; its `body_raw` has the mentions as `<@id>`, which
    // is what Discord is sent (the live shape has the raw text in both).
    let mut text = if message.body_raw.is_empty() { message.body.clone() } else { message.body_raw.clone() };
    if list_attachments && !message.attachments.is_empty() {
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str("Attachments:");
        for file in &message.attachments {
            text.push_str(&format!("\n - {}", file.name));
        }
    }
    text
}

impl Repeat {
    fn ask(&mut self, method: &str, payload: impl serde::Serialize, tag: &str) {
        if let Some(answer) = self.host.ask(method, payload, tag) {
            self.reply(tag.to_owned(), answer);
        }
    }

    fn reply(&mut self, tag: String, answer: HostReturn) {
        let Some((how, id)) = tag.split_once(':') else { return };
        let value = match answer {
            HostReturn::Ok(value) => value,
            HostReturn::Denied { reason } => {
                ui::toast_icon(&format!("Couldn't repeat: {reason}"), "close");
                return;
            }
            HostReturn::Error { message } => {
                ui::toast_icon(&format!("Couldn't repeat: {message}"), "close");
                return;
            }
            _ => {
                ui::toast_icon("Couldn't repeat: the message isn't available any more", "close");
                return;
            }
        };
        if value.is_null() {
            ui::toast_icon("Couldn't repeat: the message isn't available any more", "close");
            return;
        }
        let Ok(message) = yapfast_pdk::json::from_value::<MessageView>(value) else { return };
        let text = repeated(&message, self.host.boolean("attachments"));
        if text.trim().is_empty() {
            ui::toast_icon("Couldn't repeat: the message has nothing in it to repeat", "close");
            return;
        }
        let room = if message.room.is_empty() { self.room.clone() } else { message.room.clone() };
        if how == "reply" {
            kit::post(method::DISCORD_START_REPLY, json!({ "room": room, "message": id }));
            kit::post(method::COMPOSER_INSERT, json!({ "room": room, "text": text }));
            return;
        }
        kit::post(method::MESSAGES_SEND, json!({ "room": room, "body": text }));
    }
}

impl Repeat {
    /// The hover bar's Repeat button, when wanted.
    fn draw(&self) {
        if self.host.boolean("hover_button") {
            ui::set_slot("message.actions", ui::tree([ui::row([ui::icon_button("repeat", "repeat", "Repeat")])]));
        } else {
            ui::clear_slot("message.actions");
        }
    }
}

impl Plugin for Repeat {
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
        if let Event::RoomSelected(_) = &event {
            self.room = event.room().unwrap_or_default().to_owned();
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        let (action, target) = match input {
            Input::Menu { action, target } if action == "repeat" || action == "reply" => (action, target),
            Input::Widget { id, subject, .. } if id == "repeat" => ("repeat".to_owned(), subject),
            _ => return,
        };
        let target = target.strip_prefix("e:").or_else(|| target.strip_prefix("t:")).unwrap_or(&target).to_owned();
        // Started with a room already open, it never heard `room_selected`: ask which.
        let room = self.room.clone();
        self.ask(method::MESSAGES_GET, json!({ "room": room, "message": target }), &format!("{action}:{target}"));
    }
}

yapfast_plugin!(Repeat);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attachments_are_listed_by_name() {
        let message: MessageView = yapfast_pdk::json::from_value(json!({
            "id": "1", "room": "r", "body": "look", "at": 0,
            "author": { "id": "2", "name": "a" },
            "attachments": [{ "id": "3", "name": "cat.png", "bytes": 1, "media": "discord://x" }]
        }))
        .unwrap();
        assert_eq!(repeated(&message, true), "look\nAttachments:\n - cat.png");
        assert_eq!(repeated(&message, false), "look");
    }
}
