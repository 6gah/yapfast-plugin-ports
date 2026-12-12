//! Unsuppress Embeds: Unsuppress Embeds / Suppress Embeds rows in a message's
//! menu, a port of Vencord's UnsuppressEmbeds (GPL-3.0-or-later, rad, HypedDomi).
//! Re-implemented from the behaviour: Discord's message flag SUPPRESS_EMBEDS is
//! cleared or set through `messages.suppress_embeds`.
//!
//! The manifest's rows carry the who-may-do-it conditions (own message, or
//! Manage Messages where the menu is), so the plugin only runs the chosen row.

use kit::{Host, ui};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct UnsuppressEmbeds {
    host: Host,
}

impl UnsuppressEmbeds {
    fn run(&mut self, suppress: bool, message: &str, room: Option<&str>) {
        let Some(room) = room.filter(|room| !room.is_empty()) else {
            ui::toast_icon("Couldn't tell which conversation that message is in.", "close");
            return;
        };
        if let Some(answer) = kit::message::suppress_embeds(room, message, suppress).ask(&mut self.host, if suppress { "suppress" } else { "unsuppress" }) {
            self.finished(suppress, &answer);
        }
    }

    fn finished(&self, suppress: bool, answer: &HostReturn) {
        match answer {
            HostReturn::Ok(_) => {
                if self.host.boolean("say_done") {
                    if suppress {
                        ui::toast_icon("Embeds hidden", "eye-off");
                    } else {
                        ui::toast_icon("Embeds shown again", "image");
                    }
                }
            }
            HostReturn::Error { message } => {
                let verb = if suppress { "hide" } else { "show" };
                ui::toast_icon(&format!("Couldn't {verb} the embeds: {message}"), "close");
            }
            _ => {}
        }
    }
}

impl Plugin for UnsuppressEmbeds {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        for (tag, answer) in self.host.absorb(ctx).replies {
            match tag.as_str() {
                "suppress" => self.finished(true, &answer),
                "unsuppress" => self.finished(false, &answer),
                _ => {}
            }
        }
    }

    fn input(&mut self, ctx: &Context<'_>, input: Input) {
        if let Input::Menu { action, target } = input {
            match action.as_str() {
                "suppress" => self.run(true, &target, ctx.room()),
                "unsuppress" => self.run(false, &target, ctx.room()),
                _ => {}
            }
        }
    }
}

yapfast_plugin!(UnsuppressEmbeds);

#[cfg(test)]
mod tests {
    #[test]
    fn manifest_parses() {
        let manifest: yapfast_pdk::json::Value = yapfast_pdk::json::from_str(super::MANIFEST).expect("the manifest is JSON");
        assert_eq!(manifest["menus"].as_array().map(Vec::len), Some(4));
    }
}
