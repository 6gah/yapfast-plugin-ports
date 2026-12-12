//! Better Volume: type an exact volume for someone in your call.
//!
//! Re-implemented from the behaviour of BetterDiscord's BetterVolume by Zerthox
//! (GPL-3.0); no code of it is used. The original adds a number field under the
//! volume slider of a person's menu, for their voice and for their stream.
//! Yapfast's own sliders already go to 400 percent, so this adds only the typed
//! number (Set user volume, Set stream volume in a person's menu) and, as the
//! original's saved overrides, keeps what was typed and sets it again when the
//! person is in a call (Yapfast doesn't keep volumes a plugin sets). A number
//! is set again only while Yapfast still reports the volume the plugin left
//! (or the default); if you moved Yapfast's own slider since, that choice wins
//! and the saved number is dropped.

use std::collections::BTreeMap;

use kit::{Host, ui, voice};
use serde::{Deserialize, Serialize};
use yapfast_pdk::json::Value;
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// Yapfast's own slider scale: 100 is a voice as it comes.
const NORMAL: u16 = 100;
/// A stream's sound plays at gain 0.18 unless chosen, 54 on the slider
/// (`crates/yapfast-core/src/volume.rs`, `Kind::default_gain`).
const STREAM_NORMAL: u16 = 54;

/// The slider value that is nothing chosen.
fn normal(stream: bool) -> u16 {
    if stream { STREAM_NORMAL } else { NORMAL }
}

/// Whether two slider readings are the same volume (the host rounds).
fn same(a: u16, b: u16) -> bool {
    a.abs_diff(b) <= 1
}

/// What was typed for one person.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Saved {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    user: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stream: Option<u16>,
}

/// The dialog that is open.
#[derive(Clone, Debug)]
struct Dialog {
    person: String,
    name: String,
    stream: bool,
    percent: u16,
}

#[derive(Default)]
struct BetterVolume {
    host: Host,
    saved: BTreeMap<String, Saved>,
    /// What was set (or found as it should be) in this call, with the percent:
    /// `person` or `person/stream`.
    applied: BTreeMap<String, u16>,
    room: Option<String>,
    dialog: Option<Dialog>,
}

/// A person id without a `discord:` prefix.
fn bare(id: &str) -> &str {
    id.rsplit(':').next().unwrap_or(id)
}

/// What a field's text says, as a volume Yapfast takes: rounded, 0 to 400.
fn parse(text: &str) -> Option<u16> {
    let n: f64 = text.trim().trim_end_matches('%').trim().parse().ok()?;
    n.is_finite().then(|| n.round().clamp(0.0, f64::from(voice::MAX_PERCENT)) as u16)
}

fn key(person: &str, stream: bool) -> String {
    if stream { format!("{person}/stream") } else { person.to_owned() }
}

impl BetterVolume {
    fn open(&mut self, person: &str, stream: bool) {
        let person = bare(person).to_owned();
        let Some(now) = voice::volume(&person, stream) else {
            ui::toast("Volume can only be set for someone in your call.");
            return;
        };
        let name = self.name_of(&person);
        self.dialog = Some(Dialog { person: person.clone(), name, stream, percent: now.percent });
        self.draw();
    }

    fn name_of(&self, person: &str) -> String {
        let call: Option<Value> = kit::request::answer(&kit::request::Request::new("voice.state", Value::Null).call());
        call.as_ref()
            .and_then(|call| call["people"].as_array())
            .and_then(|people| people.iter().find(|p| p["id"].as_str().map(bare) == Some(person)))
            .and_then(|p| p["name"].as_str())
            .unwrap_or("This person")
            .to_owned()
    }

    fn draw(&self) {
        let Some(dialog) = &self.dialog else { return };
        let title = if dialog.stream { "Stream Volume" } else { "User Volume" };
        let rows = vec![
            ui::row([ui::title(title)]),
            ui::row([ui::muted(&format!("{}: type a number from 0 to 400, {} is as they come.", dialog.name, normal(dialog.stream)))]),
            ui::row([ui::number("percent", "Volume (%)", f64::from(dialog.percent), 0.0, f64::from(voice::MAX_PERCENT), 1.0)]),
            ui::row([ui::at_end(ui::button("reset", "Reset")), ui::at_end(ui::primary("done", "Done"))]),
        ];
        ui::dialog_about(&dialog.person, ui::tree(rows));
    }

    /// Sets it now and keeps it (the default is nothing to keep).
    fn apply(&mut self, person: &str, stream: bool, percent: u16) {
        voice::set_volume(person, stream, percent).done();
        let entry = self.saved.entry(person.to_owned()).or_default();
        let slot = if stream { &mut entry.stream } else { &mut entry.user };
        *slot = (percent != normal(stream)).then_some(percent);
        if *entry == Saved::default() {
            self.saved.remove(person);
        }
        self.applied.insert(key(person, stream), percent);
        self.host.put("saved", &self.saved);
    }

    fn dialog_input(&mut self, id: &str, value: &str) {
        let Some(dialog) = self.dialog.clone() else { return };
        match id {
            "percent" => {
                // An empty or half-typed field waits; a number applies at once, as the original.
                if let Some(percent) = parse(value) {
                    self.apply(&dialog.person, dialog.stream, percent);
                    if let Some(open) = self.dialog.as_mut() {
                        open.percent = percent;
                    }
                }
            }
            "reset" => {
                let normal = normal(dialog.stream);
                self.apply(&dialog.person, dialog.stream, normal);
                if let Some(open) = self.dialog.as_mut() {
                    open.percent = normal;
                }
                self.draw();
            }
            "done" => {
                self.dialog = None;
                ui::clear_slot("dialog");
            }
            _ => {}
        }
    }

    /// The call changed: set saved volumes again for whoever is newly there.
    fn call(&mut self, call: &Value) {
        let room = call["room"].as_str().map(str::to_owned);
        if room != self.room {
            self.applied.clear();
        }
        self.room = room;
        if self.room.is_none() || !self.host.boolean("reapply") {
            return;
        }
        let people: Vec<(String, bool)> = call["people"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|p| !p["own"].as_bool().unwrap_or(false))
            .filter_map(|p| Some((bare(p["id"].as_str()?).to_owned(), p["streaming"].as_bool().unwrap_or(false))))
            .collect();
        // Someone who left is set again when they come back.
        self.applied.retain(|k, _| people.iter().any(|(id, _)| bare(k.split('/').next().unwrap_or(k)) == id));
        for (id, streaming) in people {
            for stream in [false, true] {
                if stream && !streaming {
                    continue;
                }
                let k = key(&id, stream);
                let Some(entry) = self.saved.get(&id).copied() else { break };
                let Some(percent) = (if stream { entry.stream } else { entry.user }) else { continue };
                if self.applied.contains_key(&k) {
                    continue;
                }
                // Yapfast keeps its own sliders' choices but not a plugin's. A volume
                // that is neither the default nor the saved number was moved on the
                // slider since: that choice wins, and the number is forgotten.
                let now = voice::volume(&id, stream).map(|v| v.percent);
                if now.is_some_and(|now| !same(now, normal(stream)) && !same(now, percent)) {
                    self.forget(&id, stream);
                    continue;
                }
                voice::set_volume(&id, stream, percent).done();
                self.applied.insert(k, percent);
            }
        }
    }

    /// Drops a saved number.
    fn forget(&mut self, person: &str, stream: bool) {
        if let Some(entry) = self.saved.get_mut(person) {
            if stream { entry.stream = None } else { entry.user = None }
            if *entry == Saved::default() {
                self.saved.remove(person);
            }
        }
        self.host.put("saved", &self.saved);
    }
}

impl Plugin for BetterVolume {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        self.saved = self.host.get("saved").unwrap_or_default();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        self.host.absorb(ctx);
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if event.kind().as_str() == "voice_state" {
            self.call(event.payload());
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } if action == "user" || action == "stream" => self.open(&target, action == "stream"),
            Input::Widget { slot, id, value, .. } if slot == "dialog" => self.dialog_input(&id, &value),
            Input::Dismissed { slot } if slot == "dialog" => self.dialog = None,
            _ => {}
        }
    }
}

yapfast_plugin!(BetterVolume);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_parses() {
        let manifest: yapfast_pdk::json::Value = yapfast_pdk::json::from_str(MANIFEST).expect("the manifest is JSON");
        assert!(manifest["settings"].is_array());
    }

    #[test]
    fn typed_numbers() {
        assert_eq!(parse("150"), Some(150));
        assert_eq!(parse(" 12.6 % "), Some(13));
        assert_eq!(parse("9999"), Some(400));
        assert_eq!(parse("-5"), Some(0));
        assert_eq!(parse(""), None);
        assert_eq!(parse("abc"), None);
        assert_eq!(bare("discord:123"), "123");
        assert_eq!(key("1", true), "1/stream");
    }
}
