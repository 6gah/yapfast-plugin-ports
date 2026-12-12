//! Audio Options: the speed voice messages play at, and looping of sounds.
//!
//! Re-implemented from the behaviour of BetterDiscord's AudioOptions
//! (zrodevkaan); no code of it is used. The original adds an options button
//! to each voice message (download, copy the link, loop). Here the voice message's
//! menu has Download Audio and Copy Audio URL, and `ui.media_options` sets the speed
//! voice messages play at and whether they (and sounds and videos) start again.

use kit::{Host, ui};
use kit::media::MediaOptions;
use yapfast_pdk::json::json;
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct AudioOptions {
    host: Host,
}

/// What the settings ask of the players; a field the person leaves off is
/// not sent, so Yapfast keeps it (and so may another plugin).
pub fn options(set_speed: bool, speed: f64, loop_sounds: bool) -> MediaOptions {
    let mut options = MediaOptions::new();
    if set_speed {
        options = options.voice_speed(speed);
    }
    if loop_sounds {
        options = options.video_loop(true).voice_loop(true);
    }
    options
}

/// What a voice message's menu row asked for.
#[derive(Clone, Copy, PartialEq)]
enum Want {
    Copy,
    Save,
}

impl AudioOptions {
    fn apply(&self) {
        // A refused call is quiet: the players simply stay as Yapfast has them.
        options(
            self.host.boolean("set_speed"),
            self.host.number("voice_speed"),
            self.host.boolean("loop_sounds"),
        )
        .send();
    }

    /// A voice message's menu row: `target` is `<message>:0`, the recording's place in the message.
    fn row(&mut self, want: Want, target: &str) {
        let Some((message, index)) = target.rsplit_once(':') else { return };
        let room = match self.host.ask(method::ROOMS_SELECTED, json!({}), "room") {
            Some(HostReturn::Ok(room)) => room["id"].as_str().unwrap_or_default().to_owned(),
            _ => String::new(),
        };
        let tag = format!("{}:{index}", if want == Want::Copy { "copy" } else { "save" });
        if let Some(answer) = self.host.ask(method::MESSAGES_GET, json!({ "room": room, "message": message }), &tag) {
            self.found(&tag, answer);
        }
    }

    /// The message came: the recording's address is copied, or its bytes asked for.
    fn found(&mut self, tag: &str, answer: HostReturn) {
        let (want, index) = tag.split_once(':').unwrap_or((tag, "0"));
        let index: usize = index.parse().unwrap_or(0);
        let HostReturn::Ok(message) = answer else { return ui::toast("Couldn't read that voice message") };
        let Some(file) = message["attachments"].as_array().and_then(|files| files.get(index)) else { return ui::toast("That voice message has no file") };
        let (name, media) = (file["name"].as_str().unwrap_or("voice-message.ogg").to_owned(), file["media"].as_str().unwrap_or_default().to_owned());
        if media.is_empty() {
            return ui::toast("That voice message has no address");
        }
        if want == "copy" {
            match self.host.ask(method::CLIPBOARD_WRITE, json!({ "text": media }), "copied") {
                Some(HostReturn::Denied { reason }) | Some(HostReturn::Error { message: reason }) => ui::toast(&format!("Couldn't copy the address: {reason}")),
                _ => ui::toast("Copied audio URL"),
            }
        } else if let Some(answer) = self.host.ask(method::MEDIA_GET, json!({ "url": media }), &format!("bytes:{name}")) {
            self.bytes(&name, answer);
        }
    }

    /// The recording's bytes came: the save dialog opens.
    fn bytes(&mut self, name: &str, answer: HostReturn) {
        match answer {
            HostReturn::Ok(value) => match value["bytes_base64"].as_str() {
                Some(bytes) => {
                    self.host.ask(method::FILES_SAVE, json!({ "name": name, "bytes_base64": bytes }), "saved");
                }
                None => ui::toast("Couldn't read the recording"),
            },
            HostReturn::Denied { reason } | HostReturn::Error { message: reason } => ui::toast(&format!("Couldn't download {name}: {reason}")),
            _ => {}
        }
    }
}

impl Plugin for AudioOptions {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        self.apply();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            self.apply();
        }
        for (tag, answer) in answers.replies {
            if tag.starts_with("copy:") || tag.starts_with("save:") {
                self.found(&tag, answer);
            } else if let Some(name) = tag.strip_prefix("bytes:") {
                self.bytes(name, answer);
            }
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        if let Input::Menu { action, target } = input {
            match action.as_str() {
                "download" => self.row(Want::Save, &target),
                "copy_url" => self.row(Want::Copy, &target),
                _ => {}
            }
        }
    }
}

yapfast_plugin!(AudioOptions);

#[cfg(test)]
mod tests {
    use super::options;
    use yapfast_pdk::json::{self, Value, json};

    fn payload(set_speed: bool, speed: f64, loop_sounds: bool) -> Value {
        json::to_value(options(set_speed, speed, loop_sounds)).unwrap()
    }

    #[test]
    fn manifest_parses() {
        let manifest: Value = json::from_str(super::MANIFEST).expect("the manifest is JSON");
        assert!(manifest["settings"].is_array());
    }

    #[test]
    fn each_setting_sets_its_field() {
        assert_eq!(payload(true, 1.5, false), json!({ "voice_speed": 1.5 }));
        assert_eq!(payload(false, 1.5, true), json!({ "video_loop": true, "voice_loop": true }));
        assert_eq!(payload(true, 2.0, true), json!({ "voice_speed": 2.0, "video_loop": true, "voice_loop": true }));
    }

    #[test]
    fn off_sets_nothing_and_speed_is_clamped() {
        assert_eq!(payload(false, 1.5, false), json!({}));
        assert_eq!(payload(true, 9.0, false)["voice_speed"], json!(2.0));
        assert_eq!(payload(true, 0.1, false)["voice_speed"], json!(0.5));
    }
}
