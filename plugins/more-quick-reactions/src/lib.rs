//! More Quick Reactions: reactions of the person's choosing, one click away.
//!
//! Re-implemented from the behaviour of Vencord's MoreQuickReactions; no code
//! of it is used. Yapfast's slots hold two buttons on a message's hover bar and
//! four rows in its menu, so six reactions are what can be offered.

use kit::{Host, ui};
use yapfast_pdk::json::json;
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct Quick {
    host: Host,
    room: String,
}

/// The emoji listed, at most `count` (and never more than the six the slots hold).
pub fn emoji_list(text: &str, count: usize) -> Vec<String> {
    text.split_whitespace().take(count.min(6)).map(str::to_owned).collect()
}

impl Quick {
    /// The open conversation: the last one selected (a plugin that starts with one
    /// open hears of it first, with `start: true`).
    fn open_room(&mut self) -> String {
        self.room.clone()
    }

    fn emojis(&self) -> Vec<String> {
        emoji_list(&self.host.string("emojis"), self.host.integer("reaction_count").clamp(0, 6) as usize)
    }

    fn draw(&self) {
        let all = self.emojis();
        let bar: Vec<_> = all.iter().take(2).enumerate().map(|(i, e)| ui::tip(ui::button(&format!("r{i}"), e), "React")).collect();
        let menu: Vec<_> = all.iter().skip(2).enumerate().map(|(i, e)| {
            let mut row = ui::button(&format!("r{}", i + 2), &format!("React {e}"));
            row["icon"] = "smile".into();
            row
        }).collect();
        if self.host.boolean("bar") && !bar.is_empty() {
            ui::set_slot("message.actions", ui::tree([ui::row(bar)]));
        } else {
            ui::clear_slot("message.actions");
        }
        if self.host.boolean("menu") && !menu.is_empty() {
            ui::set_slot("menu.message", ui::tree(menu.into_iter().map(|b| ui::row([b]))));
        } else {
            ui::clear_slot("menu.message");
        }
    }

    fn react(&mut self, id: &str, message: &str) {
        let Some(index) = id.strip_prefix('r').and_then(|n| n.parse::<usize>().ok()) else { return };
        let Some(emoji) = self.emojis().get(index).cloned() else { return };
        let room = self.open_room();
        if room.is_empty() {
            return;
        }
        kit::post(method::MESSAGES_REACT, json!({ "room": room, "message": message, "emoji": emoji, "add": true }));
    }
}

impl Plugin for Quick {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.draw();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        if self.host.absorb(ctx).touched() {
            self.draw();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if let Event::RoomSelected(_) = &event {
            self.room = event.room().unwrap_or_default().to_owned();
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        if let Input::Widget { id, subject, .. } = input {
            self.react(&id, &subject);
        }
    }
}

yapfast_plugin!(Quick);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn at_most_six() {
        assert_eq!(emoji_list("a b  c d e f g h", 42), vec!["a", "b", "c", "d", "e", "f"]);
        assert_eq!(emoji_list("a b  c d e f g h", 5), vec!["a", "b", "c", "d", "e"]);
        assert!(emoji_list("  ", 5).is_empty());
        assert!(emoji_list("a", 0).is_empty());
    }
}
