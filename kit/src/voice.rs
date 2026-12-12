//! Calls (host-apis-b): how loud each person sounds (`voice.set_person_volume`
//! with `voice.control`, `voice.person_volume` with `voice.read`), and this
//! account's camera and screen share (`voice.set_camera`, `voice.go_live`,
//! `voice.stop_live`, with `voice.control`). All answered at once.
//!
//! ```ignore
//! kit::voice::set_volume("42", false, 150).done();
//! let now = kit::voice::volume("42", false);            // Some(PersonVolume { percent, muted })
//! kit::voice::go_live(Some(Resolution::P1080), Some(60)).done();
//! kit::voice::stop_live().done();
//! ```
//!
//! A person's volume lasts until Yapfast closes: a plugin keeps its own
//! choices (storage) and sets them again, on `voice_state` say.

use serde::Deserialize;
use yapfast_pdk::json::{Map, Value, json};
use yapfast_pdk::wire::method;

use crate::request::Request;

/// The most a person's volume goes, as Yapfast's own slider: 0 to 400, 100 as
/// they come.
pub const MAX_PERCENT: u16 = 400;

/// `voice.set_person_volume`: `person`'s voice, or their stream's sound with
/// `stream`, at `percent` (clamped to 0..=400).
pub fn set_volume(person: &str, stream: bool, percent: u16) -> Request {
    Request::new(
        method::VOICE_SET_PERSON_VOLUME,
        json!({ "person": person, "stream": stream, "percent": percent.min(MAX_PERCENT) }),
    )
}

/// How loud someone sounds now, and whether this account muted them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct PersonVolume {
    pub percent: u16,
    #[serde(default)]
    pub muted: bool,
}

/// `voice.person_volume`'s request.
pub fn volume_request(person: &str, stream: bool) -> Request {
    Request::new(method::VOICE_PERSON_VOLUME, json!({ "person": person, "stream": stream }))
}

/// `voice.person_volume`, made now; `None` when refused.
pub fn volume(person: &str, stream: bool) -> Option<PersonVolume> {
    crate::request::answer(&volume_request(person, stream).call())
}

/// `voice.set_camera`: an error out of a call.
pub fn set_camera(on: bool) -> Request {
    Request::new(method::VOICE_SET_CAMERA, json!({ "on": on }))
}

/// A share's resolution, as the encoder takes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resolution {
    P480,
    P720,
    P1080,
    P1440,
    /// The source's own.
    Source,
}

impl Resolution {
    pub fn name(self) -> &'static str {
        match self {
            Resolution::P480 => "480",
            Resolution::P720 => "720",
            Resolution::P1080 => "1080",
            Resolution::P1440 => "1440",
            Resolution::Source => "source",
        }
    }

    /// A select setting's word (`480` ... `1440`, `720p`, `source`).
    pub fn parse(word: &str) -> Option<Self> {
        match word.trim().trim_end_matches(['p', 'P']).to_ascii_lowercase().as_str() {
            "480" => Some(Resolution::P480),
            "720" => Some(Resolution::P720),
            "1080" => Some(Resolution::P1080),
            "1440" => Some(Resolution::P1440),
            "source" => Some(Resolution::Source),
            _ => None,
        }
    }
}

/// `voice.go_live`: shares the screen or window picked last (in a Wayland
/// session, what the system's dialog picks), each `None` the person's last;
/// `fps` clamped to 1..=120.
pub fn go_live(resolution: Option<Resolution>, fps: Option<u32>) -> Request {
    let mut payload = Map::new();
    if let Some(resolution) = resolution {
        payload.insert("resolution".into(), Value::from(resolution.name()));
    }
    if let Some(fps) = fps {
        payload.insert("fps".into(), Value::from(fps.clamp(1, 120)));
    }
    Request::new(method::VOICE_GO_LIVE, Value::Object(payload))
}

/// [`go_live`] with what to share and its sound, as the PDK's `volume::go_live_with` sends them: a
/// `source` (`kind` `screen`, `window` or `camera`, then an `id` or a `name` it holds) and `audio`
/// (`all`, `off`, `window`); each `None` the person's last.
pub fn go_live_with(resolution: Option<Resolution>, fps: Option<u32>, source: Option<&yapfast_pdk::volume::ShareSource<'_>>, audio: Option<&str>) -> Request {
    let mut request = go_live(resolution, fps);
    if let (Some(source), Some(payload)) = (source, request.payload.as_object_mut()) {
        payload.insert("source".into(), json!(source));
    }
    if let (Some(audio), Some(payload)) = (audio, request.payload.as_object_mut()) {
        payload.insert("audio".into(), Value::from(audio));
    }
    request
}

/// `voice.stop_live`.
pub fn stop_live() -> Request {
    Request::new(method::VOICE_STOP_LIVE, json!({}))
}


/// `voice.join` (`voice.control` and a recent click): a voice channel's call
/// or a DM's, with the camera on once connected for `video`. In another call
/// the person is asked to switch; an error for a room with no call to join.
pub fn join(room: &str, video: bool) -> Request {
    Request::new(method::VOICE_JOIN, json!({ "room": room.trim(), "video": video }))
}

/// `voice.leave` (`voice.control`): `true`, or `false` outside a call.
pub fn leave() -> Request {
    Request::new(method::VOICE_LEAVE, json!({}))
}

/// `voice_join` and `voice_leave` (`voice.read`, opt-in, coalesced): someone
/// came into or left any call the sidebar lists, not only this account's.
/// The first lists after the plugin starts say nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct VoiceMove {
    pub person: String,
    /// Their name; only `voice_join` has it.
    #[serde(default)]
    pub name: String,
    pub room: String,
}

impl VoiceMove {
    /// The payload of either event; `None` for another shape.
    pub fn read(payload: &Value) -> Option<Self> {
        yapfast_pdk::json::from_value(payload.clone()).ok().filter(|m: &Self| !m.person.is_empty())
    }
}

/// An event's kind word for someone coming in, going out.
pub const JOINED: &str = "voice_join";
pub const LEFT: &str = "voice_leave";

#[cfg(test)]
mod tests {
    use super::*;
    use yapfast_pdk::call::HostReturn;

    #[test]
    fn volumes() {
        assert_eq!(set_volume("4", true, 999).payload, json!({ "person": "4", "stream": true, "percent": 400 }));
        assert_eq!(set_volume("4", false, 50).method, "voice.set_person_volume");
        assert_eq!(volume_request("4", false).payload, json!({ "person": "4", "stream": false }));
        let read: PersonVolume = crate::request::answer(&HostReturn::Ok(json!({ "percent": 120, "muted": true }))).unwrap();
        assert_eq!(read, PersonVolume { percent: 120, muted: true });
    }

    #[test]
    fn camera_and_share() {
        assert_eq!(set_camera(true).payload, json!({ "on": true }));
        assert_eq!(go_live(Some(Resolution::P1080), Some(500)).payload, json!({ "resolution": "1080", "fps": 120 }));
        assert_eq!(go_live(None, None).payload, json!({}));
        let window = yapfast_pdk::volume::ShareSource { kind: "window", id: None, name: Some("Game") };
        assert_eq!(
            go_live_with(None, Some(30), Some(&window), Some("window")).payload,
            json!({ "fps": 30, "source": { "kind": "window", "name": "Game" }, "audio": "window" })
        );
        assert_eq!(go_live_with(None, None, None, None).payload, json!({}));
        assert_eq!(Resolution::parse("720p"), Some(Resolution::P720));
        assert_eq!(Resolution::parse("Source"), Some(Resolution::Source));
        assert_eq!(stop_live().method, "voice.stop_live");
    }

    #[test]
    fn joining_leaving_and_the_events() {
        assert_eq!(join(" discord:1:2 ", true).payload, json!({ "room": "discord:1:2", "video": true }));
        assert_eq!(join("r", false).method, "voice.join");
        assert_eq!(leave().method, "voice.leave");
        let came = VoiceMove::read(&json!({ "person": "4", "name": "Ann", "room": "discord:1:2" })).unwrap();
        assert_eq!((came.person.as_str(), came.name.as_str()), ("4", "Ann"));
        let went = VoiceMove::read(&json!({ "person": "4", "room": "discord:1:2" })).unwrap();
        assert!(went.name.is_empty());
        assert_eq!(VoiceMove::read(&json!({})), None);
        assert_eq!((JOINED, LEFT), ("voice_join", "voice_leave"));
    }
}
