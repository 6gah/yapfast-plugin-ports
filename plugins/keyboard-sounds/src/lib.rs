//! Keyboard Sounds: the OperaGX or osu! sounds as you press keys anywhere in
//! Yapfast.
//!
//! Re-implemented from the behaviour of Equicord's KeyboardSounds (GPL-3.0,
//! https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/keyboardSounds):
//! `index.ts` listens to `keydown` and `keyup` on `document`, keeps the keys
//! held down by `e.code` so a held key sounds once, skips `ignoredKeys` unless
//! the pack's `allowedIgnored` names the key (`e.key`), and plays a random
//! sound of the pack: its Backspace, Caps Lock, Enter or arrow-key sounds when
//! it has them, otherwise its clicks. Here those are the `key_down` and
//! `key_up` events (`keys.read`), which name keys as the web does. The packs
//! are `packs.ts`'s, fetched from Equicord's Equibored repository
//! (`raw.githubusercontent.com/Equicord/Equibored/main/sounds/keyboardSounds/`,
//! which is where the `github.com/.../raw/main/` addresses the original names
//! lead).

use std::collections::{HashMap, HashSet};

use kit::Host;
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::http::HttpRequest;
use yapfast_pdk::json::{self, json};
use yapfast_pdk::keys::Key;
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::base64;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// `audio.load`: the host decodes a sound once and names it, so a key press
/// sends the name instead of the file. A host without it answers an error, and
/// the file goes with each press as before.
const AUDIO_LOAD: &str = "audio.load";

const BASE: &str = "https://raw.githubusercontent.com/Equicord/Equibored/main/sounds/keyboardSounds";

/// `packs.ts`'s `ignoredKeys`, by `e.code`.
pub const IGNORED_KEYS: [&str; 23] = [
    "CapsLock",
    "ShiftLeft",
    "ShiftRight",
    "ControlLeft",
    "ControlRight",
    "AltLeft",
    "AltRight",
    "MetaLeft",
    "MetaRight",
    "ArrowUp",
    "ArrowRight",
    "ArrowLeft",
    "ArrowDown",
    "MediaPlayPause",
    "MediaStop",
    "MediaTrackNext",
    "MediaTrackPrevious",
    "MediaSelect",
    "MediaEject",
    "MediaVolumeUp",
    "MediaVolumeDown",
    "AudioVolumeUp",
    "AudioVolumeDown",
];

/// The arrow keys `index.ts` gives the pack's arrow sounds, by `e.code`.
const ARROWS: [&str; 4] = ["ArrowUp", "ArrowRight", "ArrowLeft", "ArrowDown"];

/// One pack of `packs.ts`: its sound files and the ignored keys it still
/// sounds for (`allowedIgnored`, by `e.key`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pack {
    pub others: Vec<String>,
    pub backspaces: Vec<String>,
    pub caps: Vec<String>,
    pub enters: Vec<String>,
    pub arrows: Vec<String>,
    pub allowed_ignored: Vec<&'static str>,
}

impl Pack {
    /// Every file of the pack, each once.
    pub fn files(&self) -> Vec<String> {
        let mut files: Vec<String> = Vec::new();
        for url in [&self.others, &self.backspaces, &self.caps, &self.enters, &self.arrows]
            .into_iter()
            .flatten()
        {
            if !files.contains(url) {
                files.push(url.clone());
            }
        }
        files
    }

    /// What a key going down plays, as `index.ts`'s `keydown` picks it:
    /// nothing for an ignored key the pack doesn't allow, else the pack's own
    /// list for Backspace, Caps Lock, Enter and the arrows when it has one,
    /// else its clicks. (The keys held down are the caller's.)
    pub fn sounds_for(&self, code: &str, key: Option<&str>) -> Option<&[String]> {
        if IGNORED_KEYS.contains(&code) && !key.is_some_and(|key| self.allowed_ignored.contains(&key)) {
            return None;
        }
        let list = if code == "Backspace" && !self.backspaces.is_empty() {
            &self.backspaces
        } else if code == "CapsLock" && !self.caps.is_empty() {
            &self.caps
        } else if code == "Enter" && !self.enters.is_empty() {
            &self.enters
        } else if ARROWS.contains(&code) && !self.arrows.is_empty() {
            &self.arrows
        } else if !self.others.is_empty() {
            &self.others
        } else {
            return None;
        };
        Some(list.as_slice())
    }
}

/// A pack of `packs.ts` by its setting's value; an unknown value reads as
/// the default pack, OperaGX.
pub fn pack(name: &str) -> Pack {
    let url = |dir: &str, file: &str| format!("{BASE}/{dir}/{file}");
    match name {
        "osu" => Pack {
            others: (1..=4).map(|n| url("osu", &format!("key-press-{n}.mp3"))).collect(),
            backspaces: vec![url("osu", "key-delete.mp3")],
            caps: vec![url("osu", "key-caps.mp3")],
            enters: vec![url("osu", "key-confirm.mp3")],
            arrows: vec![url("osu", "key-movement.mp3")],
            allowed_ignored: vec!["CapsLock", "ArrowUp", "ArrowRight", "ArrowLeft", "ArrowDown"],
        },
        _ => Pack {
            others: (1..=3).map(|n| url("operagx", &format!("click{n}.wav"))).collect(),
            backspaces: vec![url("operagx", "backspace.wav")],
            ..Pack::default()
        },
    }
}

/// One of `count` at random from `seed`.
pub fn random(count: usize, seed: u64) -> usize {
    let mut x = seed ^ 0x9e37_79b9_7f4a_7c15;
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
    x ^= x >> 33;
    (x % count.max(1) as u64) as usize
}

#[derive(Default)]
struct Keys {
    host: Host,
    /// `keysCurrentlyPressed`: the keys down now, by `e.code`.
    pressed: HashSet<String>,
    /// Each downloaded sound, base64, by address.
    sounds: HashMap<String, String>,
    /// The name `audio.load` gave each sound, by address, once it answered.
    loaded: HashMap<String, String>,
    /// Addresses asked for and not answered yet.
    asked: Vec<String>,
    /// Draws so far, so keys within one millisecond still pick at random.
    rolls: u64,
    warned: bool,
}

impl Keys {
    /// Asks for the chosen pack's files that aren't here yet, as the original
    /// loads a pack when it starts and when the pack changes.
    fn load(&mut self) {
        for url in pack(&self.host.string("sound")).files() {
            if self.sounds.contains_key(&url) || self.asked.contains(&url) {
                continue;
            }
            self.asked.push(url.clone());
            if let Some(answer) = self.host.ask(method::HTTP_FETCH, HttpRequest::get(url.clone()), &url) {
                self.reply(&url, answer);
            }
        }
    }

    fn reply(&mut self, url: &str, answer: HostReturn) {
        self.asked.retain(|asked| asked != url);
        let body = match answer {
            HostReturn::Ok(value) => json::from_value::<yapfast_pdk::http::HttpResponse>(value)
                .ok()
                .filter(|response| response.is_success())
                .and_then(|response| yapfast_pdk::http::body(&response).ok()),
            _ => None,
        };
        match body.filter(|body| !body.is_empty()) {
            Some(body) => {
                let encoded = base64::encode(&body);
                // Loaded once, as the original's players preload their files.
                let tag = format!("load {url}");
                if let Some(answer) = self.host.ask(AUDIO_LOAD, json!({ "sound_base64": encoded }), &tag) {
                    self.loaded_reply(url, answer);
                }
                self.sounds.insert(url.to_owned(), encoded);
            }
            None if !self.warned => {
                self.warned = true;
                kit::ui::toast("Keyboard Sounds couldn't download its sounds from GitHub");
            }
            None => {}
        }
    }

    fn loaded_reply(&mut self, url: &str, answer: HostReturn) {
        if let HostReturn::Ok(value) = answer
            && let Some(sound) = value["sound"].as_str()
        {
            self.loaded.insert(url.to_owned(), sound.to_owned());
        }
    }

    /// `getRandomSound`: one of `urls` at random, of those downloaded.
    fn play(&mut self, urls: &[String]) {
        let ready: Vec<&String> = urls.iter().filter(|url| self.sounds.contains_key(*url)).collect();
        if ready.is_empty() {
            return;
        }
        self.rolls = self.rolls.wrapping_add(1);
        let url = ready[random(ready.len(), kit::now_ms() ^ self.rolls.rotate_left(32))];
        let volume = self.host.integer("volume").clamp(0, 100);
        match self.loaded.get(url) {
            Some(sound) => kit::post(method::AUDIO_PLAY, json!({ "sound": sound, "volume": volume })),
            None => kit::post(method::AUDIO_PLAY, json!({ "sound_base64": self.sounds[url], "volume": volume })),
        }
    }

    /// `keydown`: an ignored key the pack doesn't allow says nothing, a key
    /// already down (held, repeating) says nothing, else it is down now and
    /// sounds.
    fn key_down(&mut self, code: &str, key: Option<&str>) {
        let chosen = pack(&self.host.string("sound"));
        let Some(urls) = chosen.sounds_for(code, key) else {
            return;
        };
        if !self.pressed.insert(code.to_owned()) {
            return;
        }
        let urls = urls.to_vec();
        self.play(&urls);
    }

    /// `keyup`: the key is no longer down.
    fn key_up(&mut self, code: &str) {
        self.pressed.remove(code);
    }
}

impl Plugin for Keys {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.load();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        for (tag, answer) in answers.replies {
            match tag.strip_prefix("load ") {
                Some(url) => self.loaded_reply(url, answer),
                None => self.reply(&tag, answer),
            }
        }
        if answers.settings.iter().any(|key| key == "sound") {
            self.load();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if let Some(key) = Key::from_event(&event) {
            if key.down {
                self.key_down(&key.code, key.key.as_deref());
            } else {
                self.key_up(&key.code);
            }
        }
        Ok(())
    }
}

yapfast_plugin!(Keys);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_packs_are_the_originals() {
        let operagx = pack("operagx");
        assert_eq!(operagx.others.len(), 3);
        assert!(operagx.others[2].ends_with("/operagx/click3.wav"));
        assert!(operagx.backspaces[0].ends_with("/operagx/backspace.wav"));
        assert!(operagx.caps.is_empty() && operagx.enters.is_empty() && operagx.arrows.is_empty());
        assert!(operagx.allowed_ignored.is_empty());
        let osu = pack("osu");
        assert_eq!(osu.others.len(), 4);
        assert!(osu.others[3].ends_with("/osu/key-press-4.mp3"));
        assert!(osu.backspaces[0].ends_with("/osu/key-delete.mp3"));
        assert!(osu.caps[0].ends_with("/osu/key-caps.mp3"));
        assert!(osu.enters[0].ends_with("/osu/key-confirm.mp3"));
        assert!(osu.arrows[0].ends_with("/osu/key-movement.mp3"));
        assert_eq!(osu.files().len(), 8);
        assert_eq!(pack("soft"), pack("operagx"), "an old setting reads as the default pack");
    }

    #[test]
    fn keys_pick_their_list_as_index_ts_does() {
        let osu = pack("osu");
        assert_eq!(osu.sounds_for("KeyA", None), Some(osu.others.as_slice()));
        assert_eq!(osu.sounds_for("Space", None), Some(osu.others.as_slice()));
        assert_eq!(osu.sounds_for("Backspace", Some("Backspace")), Some(osu.backspaces.as_slice()));
        assert_eq!(osu.sounds_for("CapsLock", Some("CapsLock")), Some(osu.caps.as_slice()));
        assert_eq!(osu.sounds_for("Enter", Some("Enter")), Some(osu.enters.as_slice()));
        assert_eq!(osu.sounds_for("NumpadEnter", Some("Enter")), Some(osu.others.as_slice()), "by code");
        assert_eq!(osu.sounds_for("ArrowLeft", Some("ArrowLeft")), Some(osu.arrows.as_slice()));
        assert_eq!(osu.sounds_for("ShiftLeft", Some("Shift")), None, "ignored, not allowed");
        assert_eq!(osu.sounds_for("MetaLeft", Some("Meta")), None);
        assert_eq!(osu.sounds_for("AudioVolumeUp", Some("AudioVolumeUp")), None);
        let operagx = pack("operagx");
        assert_eq!(operagx.sounds_for("CapsLock", Some("CapsLock")), None, "ignored in OperaGX");
        assert_eq!(operagx.sounds_for("ArrowUp", Some("ArrowUp")), None);
        assert_eq!(operagx.sounds_for("Enter", Some("Enter")), Some(operagx.others.as_slice()));
        assert_eq!(operagx.sounds_for("Backspace", Some("Backspace")), Some(operagx.backspaces.as_slice()));
    }

    #[test]
    fn random_stays_inside() {
        for seed in 0..100 {
            assert!(random(3, seed) < 3);
        }
    }
}
