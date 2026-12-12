//! Pause Invites Forever: pause a server's invites with no end, and resume them.
//!
//! Re-implemented from the behaviour of Vencord's PauseInvitesForever (GPL-3.0;
//! no code of it is used). Yapfast's own Security Actions pauses for 1 to 24
//! hours; this adds the indefinite pause (Discord's `INVITES_DISABLED` server
//! feature, through `servers.set_invites_disabled`) and lifting it, as menu rows
//! on a server. The manifest's rows carry who may use them (Manage Server).

use kit::{Host, ui};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct PauseInvitesForever {
    host: Host,
}

/// A menu target's server: a bare guild, or `discord:<guild>`.
pub fn server_of(target: &str) -> &str {
    kit::text::server_id(target.trim())
}

/// The tag a call is asked under, so its answer says what it was.
pub fn tag(pause: bool) -> &'static str {
    if pause { "pause" } else { "resume" }
}

/// What a refusal is said as.
pub fn failure(pause: bool, why: &str) -> String {
    let verb = if pause { "pause" } else { "resume" };
    format!("Couldn't {verb} the invites: {why}")
}

impl PauseInvitesForever {
    fn run(&mut self, pause: bool, target: &str) {
        let server = server_of(target);
        if server.is_empty() {
            ui::toast_icon("Couldn't tell which server that is.", "close");
            return;
        }
        if let Some(answer) = kit::server::set_invites_disabled(server, pause).ask(&mut self.host, tag(pause)) {
            self.finished(pause, &answer);
        }
    }

    fn finished(&self, pause: bool, answer: &HostReturn) {
        match answer {
            HostReturn::Ok(value) if *value != yapfast_pdk::json::Value::Bool(false) => {
                if self.host.boolean("say_done") {
                    if pause {
                        ui::toast_icon("Invites paused with no end", "pause");
                    } else {
                        ui::toast_icon("Invites let in again", "play");
                    }
                }
            }
            other => {
                let why = kit::request::refusal(other).unwrap_or_else(|| "Discord said no".to_owned());
                ui::toast_icon(&failure(pause, &why), "close");
            }
        }
    }
}

impl Plugin for PauseInvitesForever {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        for (tag, answer) in self.host.absorb(ctx).replies {
            match tag.as_str() {
                "pause" => self.finished(true, &answer),
                "resume" => self.finished(false, &answer),
                _ => {}
            }
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        if let Input::Menu { action, target } = input {
            match action.as_str() {
                "pause" => self.run(true, &target),
                "resume" => self.run(false, &target),
                _ => {}
            }
        }
    }
}

yapfast_plugin!(PauseInvitesForever);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_parses() {
        let manifest: yapfast_pdk::json::Value = yapfast_pdk::json::from_str(MANIFEST).expect("the manifest is JSON");
        assert_eq!(manifest["menus"].as_array().map(Vec::len), Some(4));
    }

    #[test]
    fn targets_lose_their_network() {
        assert_eq!(server_of("discord:5"), "5");
        assert_eq!(server_of(" 5 "), "5");
        assert_eq!(server_of(""), "");
    }

    #[test]
    fn refusals_name_the_verb() {
        assert_eq!(failure(true, "Missing Permissions"), "Couldn't pause the invites: Missing Permissions");
        assert_eq!(failure(false, "x"), "Couldn't resume the invites: x");
        assert_ne!(tag(true), tag(false));
    }
}
