//! Game Activity Toggle: a quick button that shows or hides the game you play.
//!
//! Re-implemented from the behaviour of Vencord's and Equicord's
//! GameActivityToggle and BetterDiscord's GameActivityToggle (GPL-3.0); no code
//! of them is used. The original reads Discord's "share my game" setting and
//! flips it. Yapfast can set it (`discord.set_activity`) but a plugin can't
//! read it, so the state the plugin last set is kept in storage and drawn
//! from there, and sent again as Yapfast starts (the original's cached state).
//! The original's Spotify switch has no call to stand on.

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::json;
use yapfast_pdk::prelude::*;

/// The call that plays one of Discord's own sounds by name.
const PLAY_BUILTIN: &str = "audio.play_builtin";

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// The button's words, as the original's tooltip.
pub fn tip(shown: bool) -> &'static str {
    if shown { "Disable Game Activity" } else { "Enable Game Activity" }
}

/// The icon: a gamepad stays one; the eye is crossed out while hidden.
pub fn icon(style: &str, shown: bool) -> &'static str {
    match (style, shown) {
        ("eye", true) => "eye",
        ("eye", false) => "eye-off",
        _ => "gamepad",
    }
}

/// `audio.play_builtin`'s volume for the slider's `volume`: Discord's
/// `playSound(name, 0.4)` sets an audio element's volume, which scales the
/// waveform by 0.4, and Yapfast squares a volume's share
/// (`sounds::gain`), so 40 is asked as 63.
pub fn loudness(volume: i64) -> i64 {
    ((volume.clamp(0, 100) as f64 / 100.0).sqrt() * 100.0).round() as i64
}

/// The slot a place setting names, and the slots to empty.
pub fn slot_for(place: &str) -> &'static str {
    match place {
        "voice" => "voice.panel",
        "call" => "call.actions",
        _ => "account.panel",
    }
}

const SLOTS: [&str; 3] = ["account.panel", "voice.panel", "call.actions"];

#[derive(Default)]
struct Toggle {
    host: Host,
    /// Whether your game is shown, as far as this plugin knows: shown until it says otherwise.
    shown: bool,
    /// What a call that isn't answered yet would undo.
    before: Option<bool>,
    /// Whether the failure to play Discord's sound was said.
    said: bool,
}

impl Toggle {
    fn draw(&self) {
        let place = self.host.string("place");
        let wanted = if self.host.boolean("show_button") { Some(slot_for(&place)) } else { None };
        for slot in SLOTS {
            if Some(slot) != wanted {
                ui::clear_slot(slot);
            }
        }
        if let Some(slot) = wanted {
            let mut button = ui::icon_button("toggle", icon(&self.host.string("icon"), self.shown), tip(self.shown));
            if !self.shown {
                // The original's redGlow: lit, in the danger tone.
                button["selected"] = true.into();
                // A call's controls light their own wash and ignore a tone.
                if self.host.boolean("glow") && slot != "call.actions" {
                    button["tone"] = "danger".into();
                }
            }
            // Over the account the strip is the plugin's own: its button goes to the row's
            // end, above the mute and deafen buttons, not at the far edge from them.
            if slot == "account.panel" {
                button = ui::at_end(button);
            }
            ui::set_slot(slot, ui::tree([ui::row([button])]));
        }
    }

    /// The original's `SoundUtils.playSound(name, .4)`: one of Discord's own
    /// sounds by its name, which Yapfast's `audio.play_builtin` plays as
    /// Yapfast's own sound for it.
    fn sound(&mut self, shown: bool) {
        let (play, pick) = if shown { ("play_enable", "enable_sound") } else { ("play_disable", "disable_sound") };
        let volume = self.host.integer("volume").clamp(0, 100);
        if !self.host.boolean(play) || volume == 0 {
            return;
        }
        let answer = kit::Request::new(PLAY_BUILTIN, json!({ "sound": self.host.string(pick), "volume": loudness(volume) })).call();
        if let Some(why) = kit::request::refusal(&answer)
            && !self.said
        {
            self.said = true;
            ui::toast(&format!("Couldn't play Discord's sound: {why}"));
        }
    }

    /// Sets the state and tells Discord; a refused call puts it back.
    fn set(&mut self, shown: bool) {
        self.before = Some(self.shown);
        self.shown = shown;
        self.host.put("shown", &shown);
        self.sound(shown);
        if self.host.boolean("notice") {
            ui::toast_icon(if shown { "Game activity shown" } else { "Game activity hidden" }, if shown { "eye" } else { "eye-off" });
        }
        self.draw();
        if let Some(answer) = self.host.ask(method::DISCORD_SET_ACTIVITY, json!({ "enabled": shown }), "set") {
            self.reply("set", answer);
        }
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        if tag != "set" {
            return;
        }
        match answer {
            HostReturn::Ok(_) => self.before = None,
            HostReturn::Denied { reason } | HostReturn::Error { message: reason } => {
                if let Some(before) = self.before.take() {
                    self.shown = before;
                    self.host.put("shown", &before);
                    self.draw();
                }
                ui::toast(&format!("Couldn't change your game activity: {reason}"));
            }
            _ => {}
        }
    }

    fn draw_page(&self) {
        let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
        let mut rows = ui::group("Button", [form(&["show_button", "place", "icon", "glow", "show_item"])]);
        rows.extend(ui::group("Feedback", [form(&["notice", "play_enable", "enable_sound", "play_disable", "disable_sound", "volume"])]));
        rows.extend(ui::group("When Yapfast starts", [form(&["restore"])]));
        let line = if self.shown { "Your game activity is shown, as far as this plugin knows." } else { "Your game activity is hidden, as far as this plugin knows." };
        rows.extend(ui::group("State", [
            ui::row([ui::muted(line)]),
            ui::row([ui::muted("Yapfast can't tell a plugin whether it is shown, so if you changed it somewhere else, set it here again.")]),
            ui::row([ui::button("page.show", "Show my game"), ui::button("page.hide", "Hide my game")]),
        ]));
        ui::set_slot("settings.page", ui::tree(rows));
    }
}

impl Plugin for Toggle {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        let kept: Option<bool> = self.host.get("shown");
        self.shown = kept.unwrap_or(true);
        // Put it back as it was left: only when a choice was ever made, and
        // only a state that differs from what Discord starts with.
        if kept == Some(false) && self.host.boolean("restore") {
            // Quiet: a refusal leaves the button showing what was chosen last.
            let _ = self.host.ask(method::DISCORD_SET_ACTIVITY, json!({ "enabled": false }), "restore");
        }
        self.draw();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let touched = answers.touched();
        for (tag, answer) in answers.replies {
            self.reply(&tag, answer);
        }
        if touched {
            self.draw();
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Widget { id, .. } if id == "toggle" => self.set(!self.shown),
            Input::Widget { slot, id, .. } if slot == "settings.page" => match id.as_str() {
                "#opened" => self.draw_page(),
                "page.show" => {
                    self.set(true);
                    self.draw_page();
                }
                "page.hide" => {
                    self.set(false);
                    self.draw_page();
                }
                _ => {}
            },
            Input::Menu { action, .. } if action == "toggle" => self.set(!self.shown),
            Input::Keybind { action } => match action.as_str() {
                "toggle" => self.set(!self.shown),
                "enable" => self.set(true),
                "disable" => self.set(false),
                _ => {}
            },
            _ => {}
        }
    }
}

yapfast_plugin!(Toggle);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_originals_volume_is_its_loudness() {
        assert_eq!(loudness(40), 63);
        assert_eq!(loudness(100), 100);
        assert_eq!(loudness(0), 0);
    }

    #[test]
    fn words_icons_and_places() {
        assert_eq!(tip(true), "Disable Game Activity");
        assert_eq!(tip(false), "Enable Game Activity");
        assert_eq!(icon("gamepad", false), "gamepad");
        assert_eq!(icon("eye", true), "eye");
        assert_eq!(icon("eye", false), "eye-off");
        assert_eq!(slot_for("voice"), "voice.panel");
        assert_eq!(slot_for("call"), "call.actions");
        assert_eq!(slot_for("anything"), "account.panel");
    }
}
