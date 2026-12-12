//! Reveal All Spoilers: hold a key and click a message to uncover every spoiler in it, with Shift every spoiler
//! of the conversation on screen.
//!
//! Ports of Vencord's RevealAllSpoilers (GPL-3.0-or-later, whqwert) and BetterDiscord's RevealAllSpoilers (DevilBro).
//! The originals patch Spoiler's `removeObscurity` and click every hidden spoiler in the message / the messages wrapper;
//! here `message_click` carries the keys and `messages.reveal_spoilers` does the uncovering as clicking each would.

use kit::Host;
use kit::message::{MessageClick, reveal_spoilers};
use yapfast_pdk::json::Value;
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct RevealAllSpoilers {
    host: Host,
}

/// What a click asks for.
#[derive(Debug, PartialEq)]
enum Reveal {
    Message,
    Conversation,
}

/// The key a setting names is held (and no other of ctrl/alt/meta).
fn held(click: &MessageClick, key: &str) -> bool {
    let (ctrl, alt, meta) = match key {
        "alt" => (click.alt, click.ctrl, click.meta),
        "meta" => (click.meta, click.ctrl, click.alt),
        _ => (click.ctrl, click.alt, click.meta),
    };
    ctrl && !alt && !meta
}

fn decide(click: &MessageClick, key: &str, chat: bool, double: bool) -> Option<Reveal> {
    if click.clicks == 1 && held(click, key) {
        // A double-click also sends its two releases as single clicks: revealing is idempotent, so no debounce.
        return Some(if click.shift && chat { Reveal::Conversation } else { Reveal::Message });
    }
    if double && click.double() && click.plain() {
        return Some(Reveal::Message);
    }
    None
}

impl RevealAllSpoilers {
    fn click(&mut self, event: &Event) {
        let Some(click) = MessageClick::read(event.payload()) else { return };
        let Some(room) = event.room().filter(|room| !room.is_empty()) else { return };
        let key = self.host.string("key");
        let chat = self.host.boolean("chat");
        let double = self.host.boolean("double");
        match decide(&click, &key, chat, double) {
            Some(Reveal::Message) => reveal_spoilers(room, Some(&click.message)).post(),
            Some(Reveal::Conversation) => reveal_spoilers(room, None).post(),
            None => {}
        }
    }
}

impl Plugin for RevealAllSpoilers {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        self.host.absorb(ctx);
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if event.kind().to_string() == "message_click" {
            self.click(&event);
        }
        Ok(())
    }
}

yapfast_plugin!(RevealAllSpoilers);

#[cfg(test)]
mod tests {
    use super::*;

    fn click(clicks: u8, keys: &[&str]) -> MessageClick {
        let has = |k: &str| keys.contains(&k);
        MessageClick { message: "d:1".into(), clicks, own: false, ctrl: has("ctrl"), shift: has("shift"), alt: has("alt"), meta: has("meta") }
    }

    #[test]
    fn manifest_parses() {
        let manifest: Value = yapfast_pdk::json::from_str(MANIFEST).expect("the manifest is JSON");
        assert!(manifest["settings"].is_array());
    }

    #[test]
    fn key_and_shift_choose_the_reach() {
        assert_eq!(decide(&click(1, &["ctrl"]), "ctrl", true, false), Some(Reveal::Message));
        assert_eq!(decide(&click(1, &["ctrl", "shift"]), "ctrl", true, false), Some(Reveal::Conversation));
        assert_eq!(decide(&click(1, &["ctrl", "shift"]), "ctrl", false, false), Some(Reveal::Message));
        assert_eq!(decide(&click(1, &[]), "ctrl", true, false), None);
        assert_eq!(decide(&click(1, &["shift"]), "ctrl", true, false), None);
        assert_eq!(decide(&click(1, &["ctrl", "alt"]), "ctrl", true, false), None);
        assert_eq!(decide(&click(1, &["alt"]), "alt", true, false), Some(Reveal::Message));
        assert_eq!(decide(&click(1, &["meta", "shift"]), "meta", true, false), Some(Reveal::Conversation));
        assert_eq!(decide(&click(1, &["ctrl"]), "alt", true, false), None);
    }

    #[test]
    fn double_click_is_opt_in_and_plain() {
        assert_eq!(decide(&click(2, &[]), "ctrl", true, false), None);
        assert_eq!(decide(&click(2, &[]), "ctrl", true, true), Some(Reveal::Message));
        assert_eq!(decide(&click(2, &["shift"]), "ctrl", true, true), None);
    }
}
