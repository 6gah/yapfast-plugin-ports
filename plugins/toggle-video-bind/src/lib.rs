//! Toggle Video Bind: a key that turns your camera on and off in a call.
//!
//! Re-implemented from the behaviour of Equicord's ToggleVideoBind (GPL-3.0,
//! mochienya); no code of it is used. The original listens for a typed key and
//! its modifiers and flips Discord's video-enabled flag. Here the person binds
//! the key in Settings > Keybinds (the manifest's `keybinds` action) and the
//! plugin reads the call (`voice.state`) and asks for the opposite
//! (`voice.set_camera`).

use kit::{Host, Request, request, ui, voice};
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::wire::method;
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct ToggleVideoBind {
    host: Host,
}

/// Whether the call says this account's camera is on: the call's own `video`,
/// or the `video` of the person marked `own`.
pub fn camera_on(call: &Value) -> bool {
    call["video"].as_bool().unwrap_or(false)
        || call["people"].as_array().into_iter().flatten().any(|p| p["own"].as_bool().unwrap_or(false) && p["video"].as_bool().unwrap_or(false))
}

/// Whether the answer to `voice.state` is a call at all.
pub fn in_call(call: &Value) -> bool {
    call["room"].as_str().is_some_and(|room| !room.is_empty())
}

impl ToggleVideoBind {
    /// `voice.state` has answered: ask for the opposite of the camera's state, or say there is no call.
    fn flip(&mut self, answer: &HostReturn) {
        let Some(call) = request::answer::<Value>(answer).filter(in_call) else {
            if self.host.boolean("say_no_call") {
                ui::toast_icon("Join a call to turn a camera on", "eye-off");
            }
            return;
        };
        let on = !camera_on(&call);
        if let Some(answer) = voice::set_camera(on).ask(&mut self.host, if on { "on" } else { "off" }) {
            self.said(on, &answer);
        }
    }

    /// A camera request has been answered: say so, if asked. A failed one (the call ended
    /// between the two calls) is quiet.
    fn said(&self, on: bool, answer: &HostReturn) {
        if request::refusal(answer).is_none() && self.host.boolean("say_result") {
            ui::toast_icon(if on { "Camera on" } else { "Camera off" }, if on { "eye" } else { "eye-off" });
        }
    }
}

impl Plugin for ToggleVideoBind {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        for (tag, answer) in answers.replies {
            match tag.as_str() {
                "state" => self.flip(&answer),
                "on" => self.said(true, &answer),
                "off" => self.said(false, &answer),
                _ => {}
            }
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        if let Input::Keybind { action } = input
            && action == "toggle_camera"
            && let Some(answer) = Request::new(method::VOICE_STATE, json!({})).ask(&mut self.host, "state")
        {
            self.flip(&answer);
        }
    }
}

yapfast_plugin!(ToggleVideoBind);

#[cfg(test)]
mod tests {
    use super::{camera_on, in_call};
    use yapfast_pdk::json::json;

    #[test]
    fn camera_is_read_from_the_call_or_the_own_person() {
        assert!(camera_on(&json!({ "video": true })));
        assert!(camera_on(&json!({ "people": [{ "own": true, "video": true }] })));
        assert!(!camera_on(&json!({ "people": [{ "own": false, "video": true }] })));
        assert!(!camera_on(&json!({ "video": false })));
    }

    #[test]
    fn a_call_has_a_room() {
        assert!(in_call(&json!({ "room": "discord:1:2" })));
        assert!(!in_call(&json!({ "room": null })));
        assert!(!in_call(&json!({})));
    }
}
