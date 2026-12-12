//! Voice Messages: record the microphone and send it as a voice message.
//!
//! Re-implemented from the behaviour of Vencord's VoiceMessages (GPL-3.0) and
//! BetterDiscord's VoiceMessages; no code of either is used. Yapfast records
//! (after the person's yes the first time, with its red bar showing while it
//! does) as Ogg Opus, the format Discord's clients send, and `messages.voice`
//! sends it with Discord's voice-message flag, length and waveform.

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Clone, Debug, PartialEq)]
enum State {
    Idle,
    Recording { room: String },
    /// A recording waits for Send or Discard.
    Ready { room: String, recording: u64, duration_ms: u64 },
}

impl Default for State {
    fn default() -> Self {
        State::Idle
    }
}

#[derive(Default)]
struct Voice {
    host: Host,
    state: State,
    /// The conversation on screen, for the keybind.
    room: String,
}

/// `m:ss`.
pub fn clock(ms: u64) -> String {
    let seconds = ms.div_ceil(1000);
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

impl Voice {
    /// The open conversation: the last one selected (a plugin that starts with one
    /// open hears of it first, with `start: true`).
    fn open_room(&mut self) -> String {
        self.room.clone()
    }

    fn draw(&self) {
        if !self.host.boolean("button") {
            ui::clear_slot("composer");
            return;
        }
        let button = match &self.state {
            State::Recording { .. } => ui::icon_button("record", "stop", "Stop recording"),
            _ => ui::icon_button("record", "mic", "Record a voice message"),
        };
        ui::set_slot("composer", ui::tree([ui::row([button])]));
    }

    fn toggle(&mut self, room: &str) {
        match &self.state {
            State::Idle | State::Ready { .. } => {
                let longest = self.host.integer("longest").clamp(1, 1200);
                self.state = State::Recording { room: room.to_owned() };
                let answer = self.host.ask(method::MICROPHONE_START, json!({ "format": "opus", "max_seconds": longest }), "recorded");
                if let Some(answer) = answer {
                    self.recorded(answer);
                }
            }
            State::Recording { .. } => kit::post(method::MICROPHONE_STOP, Value::Null),
        }
        self.draw();
    }

    fn recorded(&mut self, answer: HostReturn) {
        let State::Recording { room } = std::mem::take(&mut self.state) else { return };
        let value = match answer {
            HostReturn::Ok(value) => value,
            HostReturn::Error { message } | HostReturn::Denied { reason: message } => {
                ui::toast(&format!("Couldn't record: {message}"));
                self.draw();
                return;
            }
            _ => return,
        };
        let recording = value["recording"].as_u64().unwrap_or(0);
        let duration_ms = value["duration_ms"].as_u64().unwrap_or(0);
        if duration_ms < 300 {
            ui::toast("That recording was too short to send");
            self.draw();
            return;
        }
        if self.host.boolean("confirm") {
            self.state = State::Ready { room, recording, duration_ms };
            // Vencord's "Record Voice Message" modal: the recorder's button,
            // a Preview heading over the recording, and Send at the end.
            // The original's pill: the microphone, the time, a word for the state at its end.
            let mut preview = vec![ui::enabled(ui::icon_button("heard", "mic", "Your recording"), false), ui::text(&clock(duration_ms)), ui::at_end(ui::muted("Ready to send"))];
            if value["stopped_by"] == "length" {
                preview.push(ui::muted("It stopped at the longest length you set."));
            }
            ui::dialog(ui::tree([
                ui::row([ui::title("Record Voice Message")]),
                ui::row([ui::secondary("again", "Start recording")]),
                ui::row([ui::caption("Preview")]),
                json!({ "framed": true, "cells": preview }),
                ui::end_buttons([ui::primary("send", "Send")]),
            ]));
        } else {
            self.send(&room, recording);
        }
        self.draw();
    }

    fn send(&mut self, room: &str, recording: u64) {
        if let Some(answer) = self.host.ask(method::MESSAGES_VOICE, json!({ "room": room, "recording": recording }), "sent") {
            self.sent(answer);
        }
    }

    fn sent(&mut self, answer: HostReturn) {
        match answer {
            HostReturn::Ok(_) => ui::toast("Voice message sent"),
            HostReturn::Error { message } | HostReturn::Denied { reason: message } => ui::toast(&format!("Failed to upload voice message: {message}")),
            _ => {}
        }
    }
}

impl Plugin for Voice {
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
            match tag.as_str() {
                "recorded" => self.recorded(answer),
                "sent" => self.sent(answer),
                _ => {}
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
            Input::Widget { slot, id, subject, .. } if slot == "composer" && id == "record" => {
                let room = if subject.is_empty() { self.open_room() } else { subject };
                self.toggle(&room)
            }
            Input::Keybind { action } if action == "record" => {
                let room = match &self.state {
                    State::Recording { room } | State::Ready { room, .. } => room.clone(),
                    State::Idle => self.open_room(),
                };
                if room.is_empty() {
                    ui::toast("Open a conversation to record a voice message in");
                    return;
                }
                self.toggle(&room);
            }
            Input::Widget { slot, id, .. } if slot == "dialog" => {
                let State::Ready { room, recording, .. } = std::mem::take(&mut self.state) else { return };
                ui::clear_slot("dialog");
                match id.as_str() {
                    "send" => self.send(&room, recording),
                    "again" => self.toggle(&room),
                    _ => {}
                }
                self.draw();
            }
            Input::Dismissed { slot } if slot == "dialog" => {
                if matches!(self.state, State::Ready { .. }) {
                    self.state = State::Idle;
                }
            }
            _ => {}
        }
    }
}

yapfast_plugin!(Voice);

#[cfg(test)]
mod tests {
    #[test]
    fn clock() {
        assert_eq!(super::clock(7_200), "0:08");
        assert_eq!(super::clock(61_000), "1:01");
    }
}
