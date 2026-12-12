//! The picture viewer, the players and message times (host-apis-b):
//! `ui.media_options` and `ui.time_options` (both with `ui.modify`), and the
//! `media_open` event (with `media.read`).
//!
//! ```ignore
//! MediaOptions::new().viewer_zoom(true).zoom_speed(0.5).video_loop(true).send();
//! TimeOptions::new().same_day("[Today at] HH:mm").other("YYYY-MM-DD HH:mm").send();
//! if let Some(open) = MediaOpen::read(&event.payload) { /* open.kind, open.message, open.index */ }
//! ```
//!
//! Each field left unset stays as Yapfast has it; the first plugin to set one
//! wins. Numbers are clamped to what Yapfast takes (an out-of-range one
//! refuses the whole call there).

use serde::{Deserialize, Serialize};
use yapfast_pdk::json::{self, Value};
use yapfast_pdk::wire::method;

use crate::request::Request;

/// `ui.media_options`.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct MediaOptions {
    #[serde(skip_serializing_if = "Option::is_none")]
    viewer_zoom: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    zoom_speed: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_zoom: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    invert_scroll: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    video_loop: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    voice_loop: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    voice_speed: Option<f32>,
}

fn within(value: f64, low: f32, high: f32) -> Option<f32> {
    value.is_finite().then(|| (value as f32).clamp(low, high))
}

impl MediaOptions {
    pub fn new() -> Self {
        Self::default()
    }

    /// The viewer zooms with the wheel (the point under the pointer stays) and
    /// a drag pans the zoomed picture.
    pub fn viewer_zoom(mut self, on: bool) -> Self {
        self.viewer_zoom = Some(on);
        self
    }

    /// How much a notch zooms: 0.1 to 5, 0.5 Yapfast's own.
    pub fn zoom_speed(mut self, speed: f64) -> Self {
        self.zoom_speed = within(speed, 0.1, 5.0);
        self
    }

    /// The most it zooms in: 1 to 50, 10 Yapfast's own.
    pub fn max_zoom(mut self, most: f64) -> Self {
        self.max_zoom = within(most, 1.0, 50.0);
        self
    }

    pub fn invert_scroll(mut self, invert: bool) -> Self {
        self.invert_scroll = Some(invert);
        self
    }

    /// A timeline video or sound file starts again when it ends.
    pub fn video_loop(mut self, on: bool) -> Self {
        self.video_loop = Some(on);
        self
    }

    /// A voice message starts again when it ends.
    pub fn voice_loop(mut self, on: bool) -> Self {
        self.voice_loop = Some(on);
        self
    }

    /// How fast voice messages play: 0.5 to 2, pitch kept.
    pub fn voice_speed(mut self, speed: f64) -> Self {
        self.voice_speed = within(speed, 0.5, 2.0);
        self
    }

    /// All unset takes the plugin's options back.
    pub fn request(&self) -> Request {
        Request::new(method::UI_MEDIA_OPTIONS, self)
    }

    pub fn send(&self) -> bool {
        self.request().done()
    }
}

/// A picture opened in the viewer, or a video, sound file or voice message
/// started playing (`media_open`).
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct MediaOpen {
    /// `image`, `video`, `audio` or `voice`.
    pub kind: String,
    #[serde(default)]
    pub message: String,
    /// The attachment's place in the message.
    #[serde(default)]
    pub index: u32,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
}

impl MediaOpen {
    pub fn read(payload: &Value) -> Option<Self> {
        json::from_value(payload.clone()).ok().filter(|open: &Self| !open.kind.is_empty())
    }

    pub fn is_image(&self) -> bool {
        self.kind == "image"
    }

    /// A video, a sound file or a voice message.
    pub fn is_playing(&self) -> bool {
        matches!(self.kind.as_str(), "video" | "audio" | "voice")
    }
}

/// `ui.time_options`: a message's time on its author line in the plugin's
/// own moment.js pattern, by its day. Tokens: `YYYY YY MMMM MMM MM M DD D Do
/// dddd ddd HH H hh h mm m ss s A a`, words in `[brackets]`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct TimeOptions {
    #[serde(skip_serializing_if = "Option::is_none")]
    same_day: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    last_day: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    last_week: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    other: Option<String>,
}

/// A pattern Yapfast takes: one line, at most 64 characters; blank is unset.
fn pattern(words: &str) -> Option<String> {
    let line = words.lines().next().unwrap_or_default().trim();
    (!line.is_empty()).then(|| line.chars().take(TimeOptions::PATTERN_CHARS).collect())
}

impl TimeOptions {
    pub const PATTERN_CHARS: usize = 64;

    pub fn new() -> Self {
        Self::default()
    }

    /// Today's messages.
    pub fn same_day(mut self, pattern_words: &str) -> Self {
        self.same_day = pattern(pattern_words);
        self
    }

    /// Yesterday's.
    pub fn last_day(mut self, pattern_words: &str) -> Self {
        self.last_day = pattern(pattern_words);
        self
    }

    /// The six days before that.
    pub fn last_week(mut self, pattern_words: &str) -> Self {
        self.last_week = pattern(pattern_words);
        self
    }

    /// Any other day.
    pub fn other(mut self, pattern_words: &str) -> Self {
        self.other = pattern(pattern_words);
        self
    }

    /// One pattern for every day.
    pub fn every_day(pattern_words: &str) -> Self {
        Self::new().same_day(pattern_words).last_day(pattern_words).last_week(pattern_words).other(pattern_words)
    }

    /// All unset takes the plugin's patterns back.
    pub fn request(&self) -> Request {
        Request::new(method::UI_TIME_OPTIONS, self)
    }

    pub fn send(&self) -> bool {
        self.request().done()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use yapfast_pdk::json::json;

    #[test]
    fn media_options_clamp_to_yapfast_ranges() {
        let request = MediaOptions::new().viewer_zoom(true).zoom_speed(9.0).max_zoom(0.0).voice_speed(1.5).video_loop(false).voice_loop(true).request();
        assert_eq!(request.method, "ui.media_options");
        assert_eq!(
            request.payload,
            json!({ "viewer_zoom": true, "zoom_speed": 5.0, "max_zoom": 1.0, "video_loop": false, "voice_loop": true, "voice_speed": 1.5 })
        );
        assert_eq!(MediaOptions::new().zoom_speed(f64::NAN).request().payload, json!({}));
    }

    #[test]
    fn media_open_reads() {
        let open = MediaOpen::read(&json!({ "kind": "voice", "message": "d:1", "index": 0, "url": "https://cdn/x.ogg" })).unwrap();
        assert!(open.is_playing() && !open.is_image());
        assert_eq!(open.message, "d:1");
        assert_eq!(MediaOpen::read(&json!({ "message": "d:1" })), None);
    }

    #[test]
    fn time_patterns_are_one_short_line() {
        let request = TimeOptions::new().same_day("[Today at] HH:mm\nignored").other(" ").request();
        assert_eq!(request.method, "ui.time_options");
        assert_eq!(request.payload, json!({ "same_day": "[Today at] HH:mm" }));
        assert_eq!(TimeOptions::every_day("HH:mm:ss").request().payload["last_week"], "HH:mm:ss");
        assert_eq!(TimeOptions::new().other(&"Y".repeat(80)).request().payload["other"].as_str().unwrap().len(), 64);
    }
}
