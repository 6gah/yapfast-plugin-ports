//! Disable Cameras: keeps your own camera off in calls.
//!
//! Re-implemented from the behaviour of Equicord's DisableCameras (GPL-3.0,
//! Joona); no code of it is used. The original patches the raw voice-state
//! records Discord sends (`self_video||false` becomes `false`), so every
//! person's camera counts as off on your screen. "Hide other people's cameras"
//! (`voice.hide_video`) does that, on by default. Turning your own camera off
//! (`voice.set_camera`, always or just after you join) is an extra that starts off.

use kit::{Host, ui, voice};
use yapfast_pdk::json::Value;
use yapfast_pdk::prelude::*;
use yapfast_pdk::volume;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// Asking again sooner than this would only repeat a request still being made.
const AGAIN_MS: u64 = 1000;

#[derive(Default)]
struct DisableCameras {
    host: Host,
    /// The call being watched and when it was first seen.
    room: Option<String>,
    joined_at: u64,
    asked_at: Option<u64>,
    /// Whether this call's first switch-off was already explained with a toast.
    told_room: bool,
    /// No event heard since the plugin started yet.
    first_seen: bool,
    /// Other people's cameras are hidden by this plugin now.
    hiding: bool,
}

/// Whether the call says this account's camera is on: the call's own `video`,
/// or the `video` of the person marked `own`.
pub fn camera_on(call: &Value) -> bool {
    call["video"].as_bool().unwrap_or(false)
        || call["people"].as_array().into_iter().flatten().any(|p| p["own"].as_bool().unwrap_or(false) && p["video"].as_bool().unwrap_or(false))
}

/// Whether a camera on at `now` must go off, in `mode`, for a call joined at `joined_at`.
pub fn must_stop(mode: &str, window_s: i64, joined_at: u64, now: u64) -> bool {
    mode == "always" || (mode == "join" && now.saturating_sub(joined_at) <= (window_s.max(0) as u64) * 1000)
}

impl DisableCameras {
    /// Hides other people's cameras (`voice.hide_video`) while the setting is on, and shows them again when it goes off.
    fn others(&mut self) {
        let want = self.host.boolean("hide_others");
        if want == self.hiding {
            return;
        }
        // A failed call (no call now) is quiet.
        if volume::hide_video(want, &[]).is_ok() {
            self.hiding = want;
        }
    }
}

impl Plugin for DisableCameras {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        self.first_seen = true;
        self.others();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        if self.host.absorb(ctx).touched() {
            self.others();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if event.kind().to_string() != "voice_state" {
            return Ok(());
        }
        let (at, call) = (event.at(), event.payload());
        let room = call["room"].as_str().map(str::to_owned);
        if room != self.room {
            self.room = room;
            self.joined_at = at;
            self.asked_at = None;
            self.told_room = false;
            // A new call: its cameras are hidden afresh.
            self.hiding = false;
            self.others();
            // The plugin started inside a call that is already up: that is no join, so
            // the join window is long over.
            if self.first_seen && self.room.is_some() && call["phase"].as_str() == Some("connected") {
                self.joined_at = 0;
            }
        }
        self.first_seen = false;
        if self.room.is_none() || !camera_on(call) {
            return Ok(());
        }
        if !must_stop(&self.host.string("mode"), self.host.integer("join_seconds"), self.joined_at, at) {
            return Ok(());
        }
        if self.asked_at.is_some_and(|then| at.saturating_sub(then) < AGAIN_MS) {
            return Ok(());
        }
        self.asked_at = Some(at);
        // A failed call (the call ended meanwhile) is quiet.
        voice::set_camera(false).done();
        if !self.told_room {
            self.told_room = true;
            ui::toast_icon("Disable Cameras turned your camera off", "eye-off");
        }
        Ok(())
    }
}

yapfast_plugin!(DisableCameras);

#[cfg(test)]
mod tests {
    use super::{camera_on, must_stop};
    use yapfast_pdk::json::json;

    #[test]
    fn camera_is_read_from_the_call_or_the_own_person() {
        assert!(camera_on(&json!({ "video": true })));
        assert!(camera_on(&json!({ "people": [{ "own": true, "video": true }] })));
        assert!(!camera_on(&json!({ "people": [{ "own": false, "video": true }] })));
        assert!(!camera_on(&json!({ "video": false })));
    }

    #[test]
    fn join_mode_stops_only_inside_the_window() {
        assert!(!must_stop("never", 10, 0, 999_999));
        assert!(must_stop("always", 10, 0, 999_999));
        assert!(must_stop("join", 10, 1000, 11_000));
        assert!(!must_stop("join", 10, 1000, 11_001));
    }
}
