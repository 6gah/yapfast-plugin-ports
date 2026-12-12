//! Instant Screenshare: starts a screen share as soon as you join a call, or on a key.
//!
//! Re-implemented from the behaviour of Equicord's InstantScreenshare (GPL-3.0-or-later; HAHALOSAH, thororen, mart);
//! no code of it is used. The original calls Discord's own STREAM_START with a source picked in its settings.
//! Yapfast shares through `voice.go_live`: the source setting names a screen, window or camera (on Wayland the
//! system's dialog picks a screen or window whatever is named), and "the one you picked last" leaves it to Yapfast.

use kit::request::{answer, Request};
use kit::scope::{self, Labels as ScopeLabels};
use kit::voice::{go_live_with, stop_live, Resolution};
use kit::{form, ui, Host};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::volume::ShareSource;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

const SECTIONS: &[(&str, &[&str])] = &[("When you join a call", &["instant_screenshare", "source_kind", "source_name", "audio", "resolution", "fps"]), ("Key", &["keybind_screenshare"])];

struct Instant {
    host: Host,
    scope: scope::Picker,
    /// The call being watched; it starts a share once, as the original's `hasStreamed` does, until you leave.
    started: bool,
    /// No event heard since the plugin started yet.
    first_seen: bool,
    /// A share on its way: Yapfast hasn't answered `voice.go_live` yet, as when it asks the person
    /// first. Another start waits for that answer.
    starting: bool,
}

impl Default for Instant {
    fn default() -> Self {
        Instant {
            host: Host::default(),
            scope: scope::Picker::default().labels(ScopeLabels { mode: "Where a share starts".into(), ..ScopeLabels::default() }),
            started: false,
            first_seen: false,
            starting: false,
        }
    }
}

/// The share's size and rate the settings ask for; `None` is the one used last.
pub fn quality(resolution: &str, fps: i64) -> (Option<Resolution>, Option<u32>) {
    let resolution = if resolution == "last" { None } else { Resolution::parse(resolution) };
    (resolution, (fps >= 1).then(|| fps.clamp(1, 120) as u32))
}

/// Whether `rooms.list` says this room is a stage channel.
fn is_stage(room: &str) -> bool {
    let rooms: Option<Value> = answer(&Request::new("rooms.list", json!({ "limit": 2000 })).call());
    rooms
        .and_then(|rooms| rooms.as_array().cloned())
        .is_some_and(|rooms| rooms.iter().any(|r| r["room"].as_str() == Some(room) && r["kind"].as_str() == Some("stage")))
}

/// Whether this account is sharing a screen now (`voice.state`); false when unknown.
fn streaming() -> bool {
    let call: Option<Value> = answer(&Request::new("voice.state", Value::Null).call());
    call.is_some_and(|call| call["streaming"].as_bool().unwrap_or(false))
}

impl Instant {
    fn page(&self) {
        let mut rows = form::sections(SECTIONS);
        rows.extend(self.scope.rows("Where a share starts when you join."));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    /// Starts the share the settings describe; a refusal says why once. The answer may come later
    /// (the first share asks the person; a busy window answers after a frame or two), and is then
    /// finished in [`Plugin::answered`].
    fn start(&mut self) {
        if self.starting {
            return;
        }
        let (resolution, fps) = quality(&self.host.string("resolution"), self.host.integer("fps"));
        let name = self.host.string("source_name");
        let name = name.trim();
        let kind = self.host.string("source_kind");
        let source = (kind != "last").then(|| ShareSource { kind: &kind, id: None, name: (!name.is_empty()).then_some(name) });
        let audio = self.host.string("audio");
        let audio = (audio != "last").then_some(audio.as_str());
        self.starting = true;
        if let Some(answer) = go_live_with(resolution, fps, source.as_ref(), audio).ask(&mut self.host, "golive") {
            self.went_live(&answer);
        }
    }

    /// Yapfast's answer to the share, at once or later.
    fn went_live(&mut self, answer: &HostReturn) {
        self.starting = false;
        if let HostReturn::Denied { reason } | HostReturn::Error { message: reason } = answer {
            ui::toast_icon(&format!("Couldn't start the share: {reason}"), "eye-off");
        }
    }

    fn voice_state(&mut self, call: &Value) {
        let room = call["room"].as_str().map(str::to_owned);
        let first = std::mem::replace(&mut self.first_seen, false);
        let Some(room) = room else {
            self.started = false;
            return;
        };
        if self.started || call["phase"].as_str() != Some("connected") {
            return;
        }
        self.started = true;
        // A call that was already up when the plugin started is no join.
        if first || !self.host.boolean("instant_screenshare") || !self.scope.scope.covers(&room) {
            return;
        }
        // As the original: a stage channel never starts one.
        if is_stage(&room) {
            return;
        }
        // As the original: with a share already running, the start stops it.
        if call["streaming"].as_bool().unwrap_or(false) {
            stop_live().done();
            return;
        }
        self.start();
    }
}

impl Plugin for Instant {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        self.scope.load(&self.host);
        self.first_seen = true;
        self.page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let mut redraw = answers.touched();
        for (tag, answer) in &answers.replies {
            if tag == "golive" {
                self.went_live(answer);
                continue;
            }
            redraw |= self.scope.answered(tag, answer);
        }
        if redraw {
            self.page();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if event.kind().to_string() == "voice_state" {
            self.voice_state(event.payload());
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Keybind { action } if action == "share" => {
                if !self.host.boolean("keybind_screenshare") {
                    ui::toast("Turn on \"Use a key to start and stop a share\" in Instant Screenshare's settings");
                } else if self.starting {
                    // The last press's share hasn't been answered yet.
                } else if streaming() {
                    stop_live().done();
                } else {
                    self.start();
                }
            }
            Input::Keybind { action } if action == "toggle" => {
                let on = !self.host.boolean("instant_screenshare");
                self.host.set("instant_screenshare", on);
                ui::toast_icon(if on { "Instant Screenshare is on" } else { "Instant Screenshare is off" }, if on { "eye" } else { "eye-off" });
            }
            Input::Widget { slot, id, value, .. } if slot == "settings.page" => {
                if id == "#opened" {
                    self.scope.refresh(&mut self.host);
                    return self.page();
                }
                if self.scope.input(&mut self.host, &id, &value) | self.scope.take_redraw() {
                    self.page();
                }
            }
            _ => {}
        }
    }
}

yapfast_plugin!(Instant);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quality_follows_the_settings() {
        assert_eq!(quality("last", 0), (None, None));
        assert_eq!(quality("1080", 60), (Some(Resolution::P1080), Some(60)));
        assert_eq!(quality("source", 500), (Some(Resolution::Source), Some(120)));
        assert_eq!(quality("bogus", -3), (None, None));
    }
}
