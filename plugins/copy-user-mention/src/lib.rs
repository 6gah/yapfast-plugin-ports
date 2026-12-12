//! Copy User Mention: a person's menu row that copies `<@id>`. Yapfast's own
//! Mention row already puts the mention in the composer, so this only copies.
//!
//! Re-implemented from the behaviour of Equicord's CopyUserMention; no code of
//! it is used.

use kit::{Host, ui};
use yapfast_pdk::json::json;
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct CopyMention {
    host: Host,
}

/// The mention of a person, from the id their menu names.
pub fn mention(person: &str) -> Option<String> {
    kit::text::user_mention(person)
}

impl Plugin for CopyMention {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        self.host.absorb(ctx);
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        let Input::Menu { action, target } = input else { return };
        if action != "copy" {
            return;
        }
        let Some(text) = mention(&target) else {
            ui::toast("Couldn't copy the mention: they have no Discord ID");
            return;
        };
        kit::post(method::CLIPBOARD_WRITE, json!({ "text": text }));
        if self.host.boolean("toast") {
            ui::toast(&format!("Copied {text}"));
        }
    }
}

yapfast_plugin!(CopyMention);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mentions() {
        assert_eq!(mention("123456789012345678").as_deref(), Some("<@123456789012345678>"));
        assert_eq!(mention("bob"), None);
    }
}
