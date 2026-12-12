//! Shortcut Screenshare Screen: keys that start, stop and switch a screenshare while you are in a call.
//!
//! Re-implemented from the behaviour of nicola02nb's ShortcutScreenshareScreen for BetterDiscord (v2.0.2,
//! GPL-3.0-or-later); no code of it is used. The original dispatches Discord's own STREAM_START with a source
//! it lists itself. Yapfast shares through `voice.go_live`: a screen, a window (the game) or a camera, named by a
//! part of its name, and the share's sound (`audio`). The keys are Yapfast keybinds (Settings > Keybinds).

use kit::voice::{go_live_with, stop_live};
use kit::{Host, Request, form, request, ui};
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::volume::ShareSource;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

const SECTIONS: &[(&str, &[&str])] = &[("Default sources", &["screen_to_stream", "device_to_stream"]), ("Stream options", &["share_audio"]), ("", &["behavior_if_streaming", "show_toast"])];

/// What a key shares, as the original's `StreamType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Screen,
    Device,
    Game,
}

impl Kind {
    /// The word the original's toasts use.
    pub fn word(self) -> &'static str {
        match self {
            Kind::Screen => "screen",
            Kind::Device => "device",
            Kind::Game => "game",
        }
    }

    /// The original's `mappedSourcesTypes`: where "switch source" goes from here.
    pub fn switched(self) -> Kind {
        match self {
            Kind::Screen => Kind::Game,
            Kind::Device | Kind::Game => Kind::Screen,
        }
    }
}

/// How a toast reads: the original's `success`, `info`, `warning` and `error`.
#[derive(Clone, Copy)]
enum Tone {
    Success,
    Info,
    Warning,
    Error,
}

impl Tone {
    fn icon(self) -> &'static str {
        match self {
            Tone::Success => "check",
            Tone::Info => "eye",
            Tone::Warning => "eye-off",
            Tone::Error => "ban",
        }
    }
}

/// What `voice.go_live` is asked for a kind: the original's `getStreamOptions`, with Yapfast's names.
#[derive(Debug, PartialEq, Eq)]
pub struct Options {
    pub kind: &'static str,
    pub name: Option<String>,
    pub audio: Option<&'static str>,
}

/// The original's `getStreamOptionsFor`: the source a kind shares and the sound, or `None` when there is
/// none (no game is running).
pub fn options(kind: Kind, screen: &str, device: &str, game: Option<&str>, sound: bool) -> Option<Options> {
    let named = |name: &str| Some(name.trim()).filter(|name| !name.is_empty()).map(str::to_owned);
    match kind {
        Kind::Screen => Some(Options { kind: "screen", name: named(screen), audio: Some(if sound { "all" } else { "off" }) }),
        // A camera has no program whose sound could ride with it, so none is asked for.
        Kind::Device => Some(Options { kind: "camera", name: named(device), audio: None }),
        Kind::Game => game.and_then(named).map(|name| Options { kind: "window", name: Some(name), audio: Some(if sound { "window" } else { "off" }) }),
    }
}

struct Shortcut {
    host: Host,
    /// What this plugin started, as `whatIsStreaming` says it for the original; none once no share runs.
    current: Option<Kind>,
    /// The games Yapfast sees running, the last one the one a game share names.
    games: Vec<String>,
    /// `share_audio` as the share last got it, so a change to what it already has asks for nothing.
    applied_audio: bool,
}

impl Default for Shortcut {
    fn default() -> Self {
        Shortcut { host: Host::default(), current: None, games: Vec::new(), applied_audio: true }
    }
}

/// The call as `voice.state` answers it: connected, and sharing.
fn call_state() -> (bool, bool) {
    let call: Option<Value> = request::answer(&Request::new(method::VOICE_STATE, json!({})).call());
    match call {
        Some(call) => (call["room"].as_str().is_some_and(|room| !room.is_empty()) && call["phase"].as_str().is_none_or(|phase| phase == "connected"), call["streaming"].as_bool().unwrap_or(false)),
        None => (false, false),
    }
}

impl Shortcut {
    fn page(&self) {
        let mut rows = vec![ui::row([ui::muted("Bind the keys in Settings > Keybinds, under Shortcut Screenshare Screen.")]), ui::row([ui::button("open_keybinds", "Open keybinds")])];
        rows.extend(form::sections(SECTIONS));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    /// The original's `showToast`: said only while Show toasts is on.
    fn say(&self, words: &str, tone: Tone) {
        if self.host.boolean("show_toast") {
            ui::toast_icon(words, tone.icon());
        }
    }

    fn options_for(&self, kind: Kind) -> Option<Options> {
        options(kind, &self.host.string("screen_to_stream"), &self.host.string("device_to_stream"), self.games.last().map(String::as_str), self.host.boolean("share_audio"))
    }

    /// STREAM_START with the options for `kind`: true when Yapfast took it. A refusal of the permission says
    /// why; a source that isn't there says what the original says for one.
    fn go_live(&mut self, kind: Kind, none: &str) -> bool {
        let Some(options) = self.options_for(kind) else {
            self.say(&none.replace("{}", kind.word()), Tone::Error);
            return false;
        };
        let source = ShareSource { kind: options.kind, id: None, name: options.name.as_deref() };
        match go_live_with(None, None, Some(&source), options.audio).call() {
            HostReturn::Denied { reason } => {
                ui::toast_icon(&format!("Couldn't start the share: {reason}"), Tone::Error.icon());
                false
            }
            HostReturn::Error { .. } => {
                self.say(&none.replace("{}", kind.word()), Tone::Error);
                false
            }
            _ => {
                self.current = Some(kind);
                true
            }
        }
    }

    /// The original's `startStream`.
    fn start(&mut self, kind: Kind) {
        let (connected, streaming) = call_state();
        if !connected {
            return self.say("No active call to start screenshare!", Tone::Error);
        }
        if !streaming {
            if self.go_live(kind, "No available sources to start stream with for type {}!") {
                self.say("Screenshare started!", Tone::Success);
            }
        } else if self.host.string("behavior_if_streaming") == "toggle_source" {
            let current = self.current.unwrap_or(Kind::Screen);
            let new = if current == kind { current.switched() } else { kind };
            if self.go_live(new, "No available sources to switch to for type {}!") {
                self.say(&format!("Screenshare source switched to {}!", new.word()), Tone::Info);
            }
        } else {
            self.stop();
        }
    }

    /// The original's `stopStream`.
    fn stop(&mut self) {
        if call_state().1 {
            stop_live().done();
            self.current = None;
            self.say("Screenshare stopped!", Tone::Info);
        } else {
            self.say("No active screenshare to stop!", Tone::Warning);
        }
    }

    /// The original's `updateStream`: the same share again with the settings as they are now.
    fn update(&mut self) {
        if call_state().1 {
            let kind = self.current.unwrap_or(Kind::Screen);
            if self.go_live(kind, "No available sources to update stream with!") {
                self.say("Screenshare updated!", Tone::Info);
            }
        } else {
            self.say("No active screenshare to update!", Tone::Warning);
        }
    }

    /// The original's `toggleSwitchSource`.
    fn switch_source(&mut self) {
        if call_state().1 {
            let new = self.current.unwrap_or(Kind::Screen).switched();
            if self.go_live(new, "No available sources to switch to for type {}!") {
                self.say(&format!("Screenshare source switched to {}!", new.word()), Tone::Info);
            }
        } else {
            self.say("No active screenshare to switch source on!", Tone::Warning);
        }
    }

    /// The original's `toggleShareAudio`.
    fn toggle_audio(&mut self) {
        let on = !self.host.boolean("share_audio");
        self.host.set("share_audio", on);
        self.applied_audio = on;
        self.update();
        self.say(&format!("Stream Audio sharing {}!", if on { "enabled" } else { "disabled" }), Tone::Info);
    }
}

impl Plugin for Shortcut {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        self.applied_audio = self.host.boolean("share_audio");
        self.page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        // As the original's settings panel: Share audio changed while sharing updates the share.
        let audio = self.host.boolean("share_audio");
        if answers.settings.iter().any(|key| key == "share_audio") && audio != self.applied_audio {
            self.applied_audio = audio;
            self.update();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        let payload = event.payload();
        match event.kind().to_string().as_str() {
            "voice_state" => {
                if !payload["streaming"].as_bool().unwrap_or(false) {
                    self.current = None;
                }
            }
            "game_start" => {
                let name = payload["name"].as_str().unwrap_or_default().to_owned();
                self.games.retain(|game| *game != name);
                if !name.is_empty() {
                    self.games.push(name);
                }
            }
            "game_stop" => {
                let name = payload["name"].as_str().unwrap_or_default();
                self.games.retain(|game| game != name);
            }
            _ => {}
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Keybind { action } => match action.as_str() {
                "stream_screen" => self.start(Kind::Screen),
                "stream_device" => self.start(Kind::Device),
                "stream_game" => self.start(Kind::Game),
                "stream_stop" => self.stop(),
                "toggle_switch_source" => self.switch_source(),
                "toggle_share_audio" => self.toggle_audio(),
                _ => {}
            },
            Input::Widget { slot, id, .. } if slot == "settings.page" && id == "open_keybinds" => {
                Request::new(method::UI_OPEN_PAGE, json!({ "page": "settings/keybinds" })).call();
            }
            _ => {}
        }
    }
}

yapfast_plugin!(Shortcut);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switching_goes_screen_to_game_and_back_to_screen() {
        assert_eq!(Kind::Screen.switched(), Kind::Game);
        assert_eq!(Kind::Game.switched(), Kind::Screen);
        assert_eq!(Kind::Device.switched(), Kind::Screen);
    }

    #[test]
    fn a_screen_names_its_display_and_a_game_its_window() {
        assert_eq!(options(Kind::Screen, " Main ", "", None, true), Some(Options { kind: "screen", name: Some("Main".into()), audio: Some("all") }));
        assert_eq!(options(Kind::Screen, "", "", None, false), Some(Options { kind: "screen", name: None, audio: Some("off") }));
        assert_eq!(options(Kind::Game, "", "", Some("Doom"), true), Some(Options { kind: "window", name: Some("Doom".into()), audio: Some("window") }));
        assert_eq!(options(Kind::Game, "", "", Some("Doom"), false).map(|o| o.audio), Some(Some("off")));
    }

    #[test]
    fn a_game_with_none_running_has_no_source() {
        assert_eq!(options(Kind::Game, "", "", None, true), None);
        assert_eq!(options(Kind::Game, "", "", Some("  "), true), None);
    }

    #[test]
    fn a_device_is_a_camera_with_no_sound_asked() {
        assert_eq!(options(Kind::Device, "x", "Cam", None, true), Some(Options { kind: "camera", name: Some("Cam".into()), audio: None }));
    }
}
