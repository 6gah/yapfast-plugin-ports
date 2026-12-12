//! Preview Message: shows the draft rendered before it is sent.
//!
//! Re-implemented from the behaviour of Vencord's PreviewMessage (GPL-3.0);
//! no code of it is used. The draft is read with `composer.get_draft`, which
//! answers in the next batch, and drawn with the window's own markdown.

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct Preview {
    host: Host,
    room: String,
}

/// The preview's tree for `draft`: a title, the draft drawn in a card, its
/// counts under it and, when asked, the text as typed.
pub fn preview(draft: &str, counts: bool, limit: usize, raw: bool) -> Value {
    let mut rows = vec![ui::row([ui::title("Preview Message")])];
    if draft.trim().is_empty() {
        rows.push(ui::row([ui::empty_state("search", "The draft is empty", "Write something to see how it will look.")]));
    } else {
        rows.push(ui::card([ui::text(draft)]));
    }
    if counts {
        let characters = draft.chars().count();
        let messages = characters.div_ceil(limit.max(1)).max(1);
        let words = draft.split_whitespace().count();
        let mut line = format!("{characters} characters \u{b7} {words} words");
        if characters > limit {
            line.push_str(&format!(" \u{b7} {messages} messages at {limit} each"));
            rows.push(ui::row([ui::muted(&line), ui::badge("Too long for one message", "warning")]));
        } else {
            rows.push(ui::row([ui::muted(&line)]));
        }
    }
    if raw && !draft.is_empty() {
        rows.extend(ui::group("As typed", [ui::row([ui::code(draft)])]));
    }
    ui::tree(rows)
}

impl Preview {
    /// The open conversation: the last one selected (a plugin that starts with one
    /// open hears of it first, with `start: true`).
    fn open_room(&mut self) -> String {
        self.room.clone()
    }

    fn ask_draft(&mut self, room: &str) {
        let room = if room.is_empty() { self.open_room() } else { room.to_owned() };
        self.room = room.clone();
        self.ask(method::COMPOSER_GET_DRAFT, json!({ "room": room }), "draft");
    }

    fn show(&self, draft: &str) {
        if draft.trim().is_empty() && !self.host.boolean("empty") {
            ui::toast("Nothing to preview yet");
            return;
        }
        let tree = preview(
            draft,
            self.host.boolean("counts"),
            self.host.integer("limit").max(1) as usize,
            self.host.boolean("raw"),
        );
        if self.host.string("where") == "banner" {
            ui::set_slot("banner", tree);
        } else {
            ui::dialog(tree);
        }
    }
}

impl Preview {
    /// A call whose answer may come now or in a later batch; either way it
    /// reaches [`Self::reply`].
    fn ask(&mut self, method: &str, payload: impl serde::Serialize, tag: &str) {
        if let Some(answer) = self.host.ask(method, payload, tag) {
            self.reply(tag.to_owned(), answer);
        }
    }

    fn reply(&mut self, tag: String, answer: HostReturn) {
        match (tag.as_str(), answer) {
            ("draft", HostReturn::Ok(Value::String(draft))) => self.show(&draft),
            ("draft", HostReturn::Ok(_)) => self.show(""),
            (_, other) => log::warn(format!("the draft: {other:?}")),
        }
    }
}

impl Plugin for Preview {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        ui::set_slot("composer", ui::tree([ui::row([ui::icon_button("preview", "eye", "Preview Message")])]));
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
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

    fn command(&mut self, _ctx: &Context<'_>, _command: Command) -> Result<Reply> {
        let room = self.room.clone();
        self.ask_draft(&room);
        Ok(Reply::None)
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Widget { slot, id, subject, .. } if slot == "composer" && id == "preview" => self.ask_draft(&subject),
            Input::Keybind { action } if action == "preview" => {
                let room = self.room.clone();
                self.ask_draft(&room);
            }
            _ => {}
        }
    }
}

yapfast_plugin!(Preview);

#[cfg(test)]
mod tests {
    use super::preview;

    #[test]
    fn counts_and_the_too_long_badge() {
        let text = ports_words(&preview("**hi** there", true, 2000, false));
        assert!(text.contains("**hi** there") && text.contains("12 characters · 2 words"), "{text}");
        let long = "a".repeat(4500);
        let text = ports_words(&preview(&long, true, 2000, false));
        assert!(text.contains("3 messages at 2000 each") && text.contains("Too long"), "{text}");
    }

    fn ports_words(tree: &yapfast_pdk::json::Value) -> String {
        tree.to_string()
    }
}
