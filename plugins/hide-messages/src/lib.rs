//! Hide Messages: messages and conversations kept out of view until restart.
//!
//! Re-implemented from the behaviour of Equicord's HideMessages (GPL-3.0); no
//! code of it is used. The original hides a DM in the sidebar too; a plugin
//! can only keep messages out of view, so a hidden conversation keeps its
//! row in the list and loses its messages.

use std::collections::BTreeSet;

use kit::{Decorate, DecorateRequest, Decoration, Host, ui};
use yapfast_pdk::json::Value;
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default, serde::Serialize, serde::Deserialize)]
struct Hidden {
    messages: BTreeSet<String>,
    rooms: BTreeSet<String>,
}

#[derive(Default)]
struct Hide {
    host: Host,
    hidden: Hidden,
    loaded: bool,
}

/// The message as Yapfast names it everywhere: `d:<id>`.
pub fn named(id: &str) -> String {
    let bare = id.strip_prefix("d:").unwrap_or(id);
    format!("d:{bare}")
}

impl Hide {
    fn load(&mut self) {
        if !self.loaded {
            self.hidden = self.host.get("hidden").unwrap_or_default();
            self.loaded = true;
        }
    }

    fn save(&mut self) {
        self.host.put("hidden", &self.hidden);
        kit::redecorate();
    }

    fn draw(&self) {
        if !self.host.boolean("hide_popover_button") {
            ui::set_slot("message.actions", ui::tree([ui::row([ui::tip(ui::icon_button("hide", "eye-off", "Hide"), "Hide")])]));
        } else {
            ui::clear_slot("message.actions");
        }
    }
}

impl Decorate for Hide {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        self.load();
        if self.hidden.rooms.contains(&request.room) || self.hidden.messages.contains(&named(&request.message)) {
            return Decoration { hide: true, ..Decoration::default() }.into_answer();
        }
        None
    }
}

impl Plugin for Hide {
    fn activate(&mut self, _ctx: &Context<'_>, activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // Read now, in activate's 2 s, not one by one inside a 16 ms decoration or a 25 ms hook.
        self.host.read_all();
        // A first activation is a start of Yapfast: nothing stays hidden. One
        // after an eviction was handed the state and keeps what it had.
        if activation.state.is_none() {
            self.host.remove("hidden");
            self.loaded = true;
        }
        self.draw();
        Ok(())
    }

    fn deactivate(&mut self, _ctx: &Context<'_>) -> Result<Option<String>> {
        Ok(Some("kept".to_owned()))
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        if self.host.absorb(ctx).touched() {
            self.draw();
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        self.load();
        match input {
            Input::Widget { id, subject, .. } if id == "hide" => {
                self.hidden.messages.insert(named(&subject));
                self.save();
            }
            Input::Menu { action, target } if action == "hide" => {
                self.hidden.messages.insert(named(&target));
                self.save();
            }
            Input::Menu { action, target } if action == "hide_room" => {
                self.hidden.rooms.insert(target);
                self.save();
            }
            _ => {}
        }
    }

    fn command(&mut self, _ctx: &Context<'_>, command: Command) -> Result<Reply> {
        self.load();
        if command.name == "unhide" {
            self.hidden = Hidden::default();
            self.save();
            return Ok(Reply::notice("Everything is shown again."));
        }
        Ok(Reply::notice(format!(
            "Hidden until Yapfast restarts: {} messages and {} conversations.",
            self.hidden.messages.len(),
            self.hidden.rooms.len()
        )))
    }
}

yapfast_plugin!(Hide);
kit::export!(decorate: Hide);

#[cfg(test)]
mod tests {
    #[test]
    fn ids() {
        assert_eq!(super::named("123"), "d:123");
        assert_eq!(super::named("d:123"), "d:123");
    }
}
