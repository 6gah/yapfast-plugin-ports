//! Decode Base64: finds Base64 in a message and says what it decodes to.
//!
//! Re-implemented from the behaviour of Equicord's DecodeBase64 (BaseDecoder,
//! GPL-3.0); no code of it is used. Only what decodes to readable text counts,
//! and a word shorter than the setting is left alone, since most short words
//! are valid Base64.

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::base64;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct Decode {
    host: Host,
    room: String,
    found: Vec<String>,
}

/// What each Base64-looking piece of `body` decodes to, when it is readable.
pub fn decoded(body: &str, min_length: usize) -> Vec<String> {
    let mut out = Vec::new();
    for piece in body.split(|c: char| !(c.is_ascii_alphanumeric() || "+/=_-".contains(c))) {
        let trimmed = piece.trim_matches('=');
        if trimmed.len() < min_length || trimmed.len() % 4 == 1 {
            continue;
        }
        // URL-safe letters are the same bytes; padding is put back.
        let mut text: String = trimmed.chars().map(|c| match c { '-' => '+', '_' => '/', c => c }).collect();
        while text.len() % 4 != 0 {
            text.push('=');
        }
        let Some(bytes) = base64::decode(&text) else { continue };
        let Ok(string) = String::from_utf8(bytes) else { continue };
        let printable = string.chars().filter(|c| !c.is_control() || c.is_whitespace()).count();
        if string.is_empty() || printable * 10 < string.chars().count() * 9 {
            continue;
        }
        if !out.contains(&string) {
            out.push(string);
        }
    }
    out
}

impl Decode {
    fn draw(&self) {
        if self.host.boolean("button") {
            // The original's arrow-return icon isn't one of Yapfast's; the eye
            // (show what's hidden) is the nearest that isn't another action's.
            ui::set_slot("message.actions", ui::tree([ui::row([ui::icon_button("decode", "eye", "Decode Base64")])]));
        } else {
            ui::clear_slot("message.actions");
        }
    }

    fn start(&mut self, message: &str) {
        let room = self.room.clone();
        let tag = format!("get:{message}");
        if let Some(answer) = self.host.ask(method::MESSAGES_GET, json!({ "room": room, "message": message }), &tag) {
            self.reply(answer);
        }
    }

    fn reply(&mut self, answer: HostReturn) {
        let HostReturn::Ok(Value::Object(message)) = answer else { return };
        let body = message.get("body").and_then(Value::as_str).unwrap_or_default();
        self.found = decoded(body, self.host.integer("min_length").clamp(4, 64) as usize);
        if self.found.is_empty() {
            ui::toast("No Base64 that reads as text in that message");
            return;
        }
        if self.host.string("action") == "copy" {
            kit::post(method::CLIPBOARD_WRITE, json!({ "text": self.found.join("\n") }));
            ui::toast("Copied to clipboard!");
            return;
        }
        // Equicord's "Decoded Base64 Content" modal: a Decoded Content
        // heading over each piece in a code block, and a Copy button for
        // each at the end.
        let mut rows = vec![ui::row([ui::title("Decoded Base64 Content")]), ui::row([ui::caption("Decoded Content")])];
        for text in &self.found {
            rows.push(ui::row([ui::code(&ui::clip(text, 1500))]));
        }
        rows.push(ui::end_buttons(
            (0..self.found.len()).map(|i| {
                let words = if self.found.len() > 1 { format!("Copy Decoded Content {}", i + 1) } else { "Copy Decoded Content".to_owned() };
                ui::primary(&format!("copy{i}"), &words)
            }),
        ));
        ui::dialog(ui::tree(rows));
    }
}

impl Plugin for Decode {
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
            if tag.starts_with("get:") {
                self.reply(answer);
            }
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if let Event::RoomSelected(_) = &event {
            self.room = event.room().unwrap_or_default().to_owned();
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Widget { id, subject, .. } if id == "decode" => self.start(&subject),
            Input::Widget { id, .. } => {
                if let Some(index) = id.strip_prefix("copy").and_then(|n| n.parse::<usize>().ok())
                    && let Some(text) = self.found.get(index)
                {
                    kit::post(method::CLIPBOARD_WRITE, json!({ "text": text }));
                    ui::toast("Decoded content copied to clipboard!");
                }
            }
            Input::Menu { action, target } if action == "decode" => self.start(&target),
            _ => {}
        }
    }
}

yapfast_plugin!(Decode);

#[cfg(test)]
mod tests {
    use super::decoded;

    #[test]
    fn readable_base64_only() {
        // "hello there, friend" and "secret"
        assert_eq!(decoded("look: aGVsbG8gdGhlcmUsIGZyaWVuZA== and c2VjcmV0", 8), vec!["hello there, friend", "secret"]);
        assert!(decoded("just some ordinary words here", 4).is_empty());
        assert!(decoded("//8AAP8AAA==", 4).is_empty(), "bytes that aren't text");
        assert_eq!(decoded("c2VjcmV0", 9), Vec::<String>::new());
    }
}
