//! Wait For Slot: queue for a full voice channel and be offered the spot when someone leaves.
//!
//! A port of Equicord's WaitForSlot (GPL-3.0-or-later, omaw and prism,
//! https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/equicordplugins/waitForSlot).
//! A channel's user limit and who is in it come from `rooms.get` (host-r20): Join queue queues for a full channel
//! (any channel, with the Queue for any channel switch), and when someone leaves it (`voice_leave`) and a spot is
//! free the notice offers it; joining needs a click, so the notice has a Join button.

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::http::{HttpRequest, HttpResponse};
use yapfast_pdk::json::{self, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// The original's `NOTIFICATION_AUDIO_URL`.
const NOTIFICATION: &str = "https://raw.githubusercontent.com/Equicord/Equibored/main/sounds/waitForSlot/notification.mp3";

#[derive(Default)]
struct WaitForSlot {
    host: Host,
    waiting: Option<String>,
    /// The notification sound, base64, once downloaded.
    sound: Option<String>,
    asked: bool,
}

/// What is known of a voice channel: its name, who is in it, and its limit (none when it has none).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Spot {
    name: String,
    people: usize,
    limit: Option<usize>,
}

impl Spot {
    fn read(room: &yapfast_pdk::json::Value) -> Spot {
        Spot {
            name: room["name"].as_str().unwrap_or("the channel").to_owned(),
            people: room["voice"].as_array().map_or(0, Vec::len),
            limit: room["user_limit"].as_u64().map(|n| n as usize).filter(|n| *n > 0),
        }
    }

    /// Full as the original tells it: a limit, and as many people as it allows.
    fn full(&self) -> bool {
        self.limit.is_some_and(|limit| self.people >= limit)
    }

    /// "4 of 5 in" or "4 in, no limit".
    fn count(&self) -> String {
        match self.limit {
            Some(limit) => format!("{} of {limit} in", self.people),
            None => format!("{} in, no limit", self.people),
        }
    }
}

fn spot(room: &str) -> Spot {
    match kit::Request::new(method::ROOMS_GET, json!({ "room": room })).call() {
        HostReturn::Ok(v) => Spot::read(&v),
        _ => Spot { name: "the channel".to_owned(), ..Spot::default() },
    }
}

impl WaitForSlot {
    /// Fetches the notification sound when it is wanted and isn't here yet.
    fn download(&mut self) {
        if self.sound.is_some() || self.asked || !self.host.boolean("notification_sound") {
            return;
        }
        self.asked = true;
        if let Some(answer) = self.host.ask(method::HTTP_FETCH, HttpRequest::get(NOTIFICATION), "sound") {
            self.sound_arrived(answer);
        }
    }

    fn sound_arrived(&mut self, answer: HostReturn) {
        self.asked = false;
        let body = match answer {
            HostReturn::Ok(value) => json::from_value::<HttpResponse>(value)
                .ok()
                .filter(HttpResponse::is_success)
                .and_then(|response| yapfast_pdk::http::body(&response).ok()),
            _ => None,
        };
        match body.filter(|body| !body.is_empty()) {
            Some(body) => self.sound = Some(yapfast_pdk::wire::base64::encode(&body)),
            None => ui::toast_icon("Wait For Slot couldn't download its sound from GitHub", "close"),
        }
    }

    /// The sound of a slot opening, as the original plays it.
    fn chime(&self) {
        if let (true, Some(sound)) = (self.host.boolean("notification_sound"), &self.sound) {
            kit::post(method::AUDIO_PLAY, json!({ "sound_base64": sound }));
        }
    }
}

impl Plugin for WaitForSlot {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        self.download();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        for (tag, answer) in answers.replies {
            if tag == "sound" {
                self.sound_arrived(answer);
            }
        }
        if answers.settings.iter().any(|key| key == "notification_sound") {
            self.download();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if event.kind().to_string() != "voice_leave" {
            return Ok(());
        }
        let Some(queued) = self.waiting.clone() else { return Ok(()) };
        if event.payload()["room"].as_str() != Some(queued.as_str()) {
            return Ok(());
        }
        let now = spot(&queued);
        if now.full() {
            // Someone left, somebody else took the spot: keep waiting, as the original does.
            return Ok(());
        }
        self.chime();
        if !self.host.boolean("keep_waiting") {
            self.waiting = None;
        }
        if self.host.boolean("notification_notice") {
            let name = now.name;
            ui::set_slot(
                "toast",
                ui::tree([ui::row([ui::list_row(
                    "",
                    &ui::clip(&format!("A spot may have opened in {name}"), 80),
                    "Someone just left",
                    false,
                    [ui::small(ui::primary(&format!("join:{queued}"), "Join"))],
                )])]),
            );
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } if action == "vc-wait-for-slot" => {
                if self.waiting.as_deref() == Some(target.as_str()) {
                    self.waiting = None;
                    ui::toast_icon("Left the queue", "close");
                } else {
                    let now = spot(&target);
                    if !now.full() && !self.host.boolean("queue_any") {
                        // The original offers the queue on a full channel only.
                        ui::toast_icon(&format!("{} isn't full ({}): join it from its row", now.name, now.count()), "headphones");
                        return;
                    }
                    self.waiting = Some(target);
                    ui::toast_icon(&format!("Waiting for a spot in {} ({})", now.name, now.count()), "headphones");
                }
            }
            Input::Widget { slot, id, .. } if slot == "toast" => {
                if let Some(room) = id.strip_prefix("join:") {
                    ui::clear_slot("toast");
                    if let Some(why) = kit::request::refusal(&kit::voice::join(room, false).call()) {
                        ui::toast_icon(&format!("Couldn't join: {why}"), "close");
                    } else if self.waiting.as_deref() == Some(room) {
                        self.waiting = None;
                    }
                }
            }
            _ => {}
        }
    }
}

yapfast_plugin!(WaitForSlot);

#[cfg(test)]
mod tests {
    use super::Spot;
    use yapfast_pdk::json::json;

    #[test]
    fn a_channel_is_full_at_its_limit() {
        let full = Spot::read(&json!({ "name": "Lounge", "user_limit": 2, "voice": [{ "id": "1" }, { "id": "2" }] }));
        assert!(full.full());
        assert_eq!(full.count(), "2 of 2 in");
        let roomy = Spot::read(&json!({ "name": "Lounge", "user_limit": 5, "voice": [{ "id": "1" }] }));
        assert!(!roomy.full());
        let open = Spot::read(&json!({ "name": "Lounge", "voice": [{ "id": "1" }] }));
        assert!(!open.full());
        assert_eq!(open.count(), "1 in, no limit");
    }

    #[test]
    fn manifest_has_the_row() {
        let m: yapfast_pdk::json::Value = yapfast_pdk::json::from_str(super::MANIFEST).expect("JSON");
        assert_eq!(m["menus"][0]["when"]["voice"], true);
    }
}
