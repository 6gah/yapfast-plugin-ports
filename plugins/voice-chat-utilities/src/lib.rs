//! Voice Chat Utilities: whole-channel actions on a voice channel's people.
//!
//! A port of Equicord's VoiceChatUtilities (GPL-3.0-or-later, D3SOX and nickwoah, originally by dutake,
//! https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/equicordplugins/voiceChatUtils).
//! The original patches each member through Discord's REST; here it is `discord.moderate`
//! (mute, unmute, deafen, undeafen, disconnect, move; `servers.manage`, Discord's permissions decide), one
//! person at a time, a batch then a pause, as the original's `waitAfter` and `waitSeconds`.

use std::collections::VecDeque;

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::timers;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct VoiceChatUtilities {
    host: Host,
    /// What is left to do: (server, person, action, channel).
    queue: VecDeque<(String, String, &'static str, Option<String>)>,
    label: &'static str,
    done: u32,
    failed: u32,
    last_error: String,
    waiting: bool,
    /// Move all's dialog: the room being emptied, its server and the choices by name.
    moving: Option<(String, String, Vec<(String, String)>)>,
    sent: u32,
}

/// What a menu row does, with the sentence for the note.
fn action_of(menu: &str) -> Option<(&'static str, &'static str)> {
    Some(match menu {
        "voice-tools-disconnect-all" => ("disconnect", "Disconnected"),
        "voice-tools-mute-all" => ("mute", "Muted"),
        "voice-tools-unmute-all" => ("unmute", "Unmuted"),
        "voice-tools-deafen-all" => ("deafen", "Deafened"),
        "voice-tools-undeafen-all" => ("undeafen", "Undeafened"),
        _ => return None,
    })
}

fn bare(id: &str) -> &str {
    yapfast_pdk::discord::person_id(id)
}

impl VoiceChatUtilities {
    fn me(&self) -> String {
        match kit::Request::new(method::ACCOUNT_ME, json!({})).call() {
            HostReturn::Ok(v) => v["id"].as_str().map(|s| bare(s).to_owned()).unwrap_or_default(),
            _ => String::new(),
        }
    }

    /// The room and the people in it, as the sidebar lists them.
    fn people(&self, room: &str) -> Option<(String, Vec<(String, bool)>)> {
        let HostReturn::Ok(v) = kit::Request::new(method::ROOMS_GET, json!({ "room": room })).call() else { return None };
        let server = v["server"].as_str()?.to_owned();
        let me = self.me();
        let people = v["voice"]
            .as_array()?
            .iter()
            .filter_map(|p| {
                let id = bare(p["id"].as_str()?).to_owned();
                Some((id.clone(), id == me || p["own"].as_bool() == Some(true)))
            })
            .collect();
        Some((server, people))
    }

    fn begin(&mut self, room: &str, action: &'static str, label: &'static str, to: Option<&str>) {
        let Some((server, people)) = self.people(room) else {
            ui::toast_icon("Couldn't read who is in that channel", "close");
            return;
        };
        let with_me = self.host.boolean("include_self") || action == "move";
        for (id, own) in people {
            if own && !with_me {
                continue;
            }
            self.queue.push_back((server.clone(), id, action, to.map(str::to_owned)));
        }
        if self.queue.is_empty() {
            ui::toast_icon("There is nobody to do that to", "close");
            return;
        }
        self.label = label;
        self.done = 0;
        self.failed = 0;
        self.sent = 0;
        self.last_error.clear();
        self.step();
    }

    /// One batch, then a pause.
    fn step(&mut self) {
        let batch = (self.host.number("wait_after").round().max(1.0)) as u32;
        let mut n = 0;
        while n < batch {
            let Some((server, person, action, to)) = self.queue.pop_front() else { break };
            let m = match action {
                "move" => kit::moderate::move_to(&server, &person, to.as_deref().unwrap_or_default()),
                "disconnect" => kit::moderate::disconnect(&server, &person),
                "mute" => kit::moderate::mute(&server, &person, true),
                "unmute" => kit::moderate::mute(&server, &person, false),
                "deafen" => kit::moderate::deafen(&server, &person, true),
                _ => kit::moderate::deafen(&server, &person, false),
            };
            self.sent += 1;
            if let Some(answer) = m.request().ask(&mut self.host, "mod") {
                self.settle(&answer);
            }
            n += 1;
        }
        if self.queue.is_empty() {
            self.waiting = false;
            self.finish_soon();
        } else {
            self.waiting = true;
            let ms = (self.host.number("wait_seconds") * 1000.0).round().max(500.0) as u64;
            let _ = timers::after(ms, "next");
        }
    }

    fn settle(&mut self, answer: &HostReturn) {
        match kit::request::refusal(answer) {
            None => self.done += 1,
            Some(why) => {
                self.failed += 1;
                self.last_error = why;
            }
        }
        self.finish_soon();
    }

    fn finish_soon(&mut self) {
        if self.queue.is_empty() && !self.waiting && self.done + self.failed >= self.sent && self.sent > 0 {
            let word = self.label;
            let text = if self.failed == 0 {
                format!("{word} {} {}", self.done, if self.done == 1 { "person" } else { "people" })
            } else {
                format!("{word} {}, Discord refused {}: {}", self.done, self.failed, ui::clip(&self.last_error, 80))
            };
            self.sent = 0;
            if self.host.boolean("report") {
                ui::toast_icon(&text, if self.failed == 0 { "check" } else { "close" });
            }
        }
    }

    fn mention(&self, room: &str) {
        let Some((_, people)) = self.people(room) else { return };
        let mut text = String::new();
        for (id, own) in people {
            if !own {
                text.push_str(&format!("<@{id}> "));
            }
        }
        if text.is_empty() {
            ui::toast_icon("There is nobody to mention", "close");
            return;
        }
        // Into the box of the conversation that is open, as the original's chat input.
        let open = match kit::Request::new(method::ROOMS_SELECTED, json!({})).call() {
            HostReturn::Ok(v) => v["id"].as_str().map(str::to_owned),
            _ => None,
        };
        if let Some(open) = open {
            kit::Request::new(method::COMPOSER_INSERT, json!({ "room": open, "text": text })).post();
        }
    }

    fn move_dialog(&mut self, room: &str) {
        let Some((server, _)) = self.people(room) else { return };
        let HostReturn::Ok(Value::Array(rooms)) = kit::Request::new(method::ROOMS_LIST, json!({})).call() else { return };
        // Yapfast tells a plugin of a voice channel when someone is in it: an empty one isn't listed as voice.
        let choices: Vec<(String, String)> = rooms
            .iter()
            .filter(|r| r["server"].as_str() == Some(server.as_str()) && r["id"].as_str() != Some(room) && r["voice"].is_array())
            .filter_map(|r| Some((r["name"].as_str()?.to_owned(), r["id"].as_str()?.to_owned())))
            .collect();
        if choices.is_empty() {
            ui::toast_icon("No other voice channel with people in it is listed", "close");
            return;
        }
        let names: Vec<&str> = choices.iter().map(|(n, _)| n.as_str()).collect();
        ui::dialog(ui::tree([
            ui::row([ui::title("Move all")]),
            ui::row([ui::muted("Everyone in this channel, you too, is moved to the channel you pick.")]),
            ui::row([ui::dropdown("target", "Move to", &names, names[0])]),
            ui::dialog_buttons(Some(("move_cancel", "Cancel")), ("move_go", "Move all"), "primary"),
        ]));
        let first = choices[0].1.clone();
        self.moving = Some((room.to_owned(), first, choices));
    }
}

impl Plugin for VoiceChatUtilities {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        for (_, answer) in self.host.absorb(ctx).replies {
            self.settle(&answer);
        }
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag == "next" {
            self.waiting = false;
            if self.queue.is_empty() {
                self.finish_soon();
            } else {
                self.step();
            }
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } => {
                if action == "voice-tools-mention-all" {
                    self.mention(&target);
                } else if action == "voice-tools-move-all" {
                    self.move_dialog(&target);
                } else if let Some((what, label)) = action_of(&action) {
                    self.begin(&target, what, label, None);
                }
            }
            Input::Widget { slot, id, value, .. } if slot == "dialog" => match id.as_str() {
                "target" => {
                    if let Some((_, to, choices)) = &mut self.moving
                        && let Some((_, room)) = choices.iter().find(|(n, _)| *n == value)
                    {
                        *to = room.clone();
                    }
                }
                "move_go" => {
                    ui::clear_slot("dialog");
                    if let Some((room, to, _)) = self.moving.take() {
                        self.begin(&room, "move", "Moved", Some(bare_room(&to)));
                    }
                }
                "move_cancel" => {
                    ui::clear_slot("dialog");
                    self.moving = None;
                }
                _ => {}
            },
            _ => {}
        }
    }
}

/// A channel's bare id from `discord:<server>:<channel>`.
fn bare_room(room: &str) -> &str {
    room.rsplit(':').next().unwrap_or(room)
}

yapfast_plugin!(VoiceChatUtilities);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_map_to_actions() {
        assert_eq!(action_of("voice-tools-mute-all"), Some(("mute", "Muted")));
        assert_eq!(action_of("voice-tools-mention-all"), None);
    }

    #[test]
    fn channel_id_is_bare() {
        assert_eq!(bare_room("discord:1:2"), "2");
        assert_eq!(bare("discord:42"), "42");
    }
}
