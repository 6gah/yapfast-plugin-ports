//! New Server Settings: mutes a server as soon as it is joined.
//!
//! Re-implemented from the behaviour of Vencord's NewGuildSettings; no code of
//! it is used. Yapfast lets a plugin mute a server and nothing more of a
//! server's notification settings, so that is the one thing it sets.

use kit::{Host, ui};
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct NewServer {
    host: Host,
}

/// How a server is muted for a setting, as `discord.set_mute` takes it.
pub fn muting(setting: &str) -> Option<Value> {
    match setting {
        "always" => Some(json!("always")),
        "hour" => Some(json!({ "minutes": 60 })),
        "day" => Some(json!({ "minutes": 1440 })),
        _ => None,
    }
}

impl Plugin for NewServer {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        self.host.absorb(ctx);
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if event.kind().to_string() != "server_join" {
            return Ok(());
        }
        let payload = event.payload();
        let (Some(server), name) = (payload["server"].as_str(), payload["name"].as_str().unwrap_or("a server")) else {
            return Ok(());
        };
        let Some(how) = muting(&self.host.string("mute")) else { return Ok(()) };
        kit::post(method::DISCORD_SET_MUTE, json!({ "room": server, "muting": how }));
        if self.host.boolean("toast") {
            ui::toast(&format!("Muted {name}, which you just joined"));
        }
        Ok(())
    }

    /// The server's menu row: the same mute, for a server already joined.
    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        let Input::Menu { action, target } = input else { return };
        if action != "apply" {
            return;
        }
        match muting(&self.host.string("mute")) {
            Some(how) => {
                kit::post(method::DISCORD_SET_MUTE, json!({ "room": target, "muting": how }));
                if self.host.boolean("toast") {
                    ui::toast("Muted the server");
                }
            }
            None => ui::toast("Mute is set to Never, so there is nothing to apply"),
        }
    }
}

yapfast_plugin!(NewServer);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mutes() {
        assert_eq!(muting("always"), Some(json!("always")));
        assert_eq!(muting("day"), Some(json!({ "minutes": 1440 })));
        assert_eq!(muting("off"), None);
    }
}
