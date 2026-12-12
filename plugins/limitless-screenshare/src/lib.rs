//! Limitless Screenshare: Go Live at a frame rate from 1 to 120, from a dialog.
//!
//! Re-implemented from the behaviour of Equicord's LimitlessScreenshare
//! (GPL-3.0); no code of it is used. The original patches Discord's stream
//! menus to add sliders and presets for resolution and frame rate. Yapfast's
//! own share menu already offers 480p to Source at 15, 30 or 60 fps, so what
//! this adds is what it lacks: any frame rate from 1 to 120 (a typed number
//! and presets of your own) and a Go live that uses it, through `voice.go_live`.

use kit::{Host, ui};
use kit::voice::{Resolution, go_live, stop_live};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::Value;
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// Every resolution Yapfast's encoder takes, with the label it is shown by.
const RESOLUTIONS: [(&str, &str); 5] = [("480", "480p"), ("720", "720p"), ("1080", "1080p"), ("1440", "1440p"), ("source", "Source")];

/// The presets the setting names: numbers in 1..=`max`, each once, ascending.
pub fn presets(text: &str, max: u32) -> Vec<u32> {
    let mut found: Vec<u32> = text
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter_map(|word| word.parse::<u32>().ok())
        .filter(|fps| (1..=max.clamp(1, 120)).contains(fps))
        .collect();
    found.sort_unstable();
    found.dedup();
    found
}

/// A typed frame rate: a number clamped to 1..=`max`; `None` while the field is empty or half typed.
pub fn typed_fps(text: &str, max: u32) -> Option<u32> {
    let value: f64 = text.trim().parse().ok()?;
    if !value.is_finite() {
        return None;
    }
    Some((value.round() as i64).clamp(1, max.clamp(1, 120) as i64) as u32)
}

/// Whether this account is sharing a screen now (`voice.state`); false when unknown.
fn streaming() -> bool {
    let call: Option<Value> = kit::request::answer(&kit::request::Request::new("voice.state", Value::Null).call());
    call.is_some_and(|call| call["streaming"].as_bool().unwrap_or(false))
}

#[derive(Default)]
struct Limitless {
    host: Host,
    dialog: bool,
    resolution: String,
    fps: u32,
    /// A Go live on its way: Yapfast hasn't answered the share (or the stop
    /// before it) yet, as when it asks the person first. A second click waits.
    starting: bool,
}

impl Limitless {
    fn max_fps(&self) -> u32 {
        self.host.integer("max_fps").clamp(1, 120) as u32
    }

    /// The resolutions the settings offer; never none.
    fn offered(&self) -> Vec<(&'static str, &'static str)> {
        let shown: Vec<_> = RESOLUTIONS.iter().copied().filter(|(value, _)| self.host.boolean(&format!("show_{value}"))).collect();
        if shown.is_empty() { RESOLUTIONS.to_vec() } else { shown }
    }

    fn start_pick(&mut self) {
        let remembered: Option<(String, u32)> = if self.host.boolean("remember") { self.host.get("last") } else { None };
        let (resolution, fps) = remembered
            .unwrap_or_else(|| (self.host.string("default_resolution"), self.host.integer("default_fps").clamp(1, 120) as u32));
        self.fps = fps.clamp(1, self.max_fps());
        self.resolution = if Resolution::parse(&resolution).is_some() { resolution } else { "1080".into() };
        if !self.offered().iter().any(|(value, _)| *value == self.resolution) {
            self.resolution = self.offered()[0].0.to_owned();
        }
    }

    fn draw(&self) {
        let button = ui::tree([ui::row([ui::icon_button("open", "sparkles", "Stream quality")])]);
        match self.host.string("button").as_str() {
            "panel" => {
                ui::set_slot("voice.panel", button);
                ui::clear_slot("call.actions");
            }
            "call" => {
                ui::set_slot("call.actions", button);
                ui::clear_slot("voice.panel");
            }
            _ => {
                ui::clear_slot("voice.panel");
                ui::clear_slot("call.actions");
            }
        }
        if self.dialog {
            self.draw_dialog();
        }
    }

    fn draw_dialog(&self) {
        let offered = self.offered();
        let labels: Vec<&str> = offered.iter().map(|(_, label)| *label).collect();
        let current = offered.iter().find(|(value, _)| *value == self.resolution).map(|(_, label)| *label).unwrap_or("");
        let max = self.max_fps();
        let mut rows = vec![
            ui::row([ui::title("Stream quality")]),
            ui::row([ui::setting("Resolution", "Yapfast's own sizes; Source is the screen's.", ui::dropdown("resolution", "", &labels, current))]),
            ui::row([ui::setting(
                "Frame rate",
                &format!("1 to {max} frames a second."),
                ui::number("fps", "", f64::from(self.fps), 1.0, f64::from(max), 1.0),
            )]),
        ];
        let presets = presets(&self.host.string("fps_presets"), max);
        if !presets.is_empty() {
            let labels: Vec<String> = presets.iter().map(|fps| format!("{fps} fps")).collect();
            let shown: Vec<&str> = labels.iter().map(String::as_str).collect();
            let current = presets.iter().position(|fps| *fps == self.fps).map(|at| labels[at].as_str()).unwrap_or("");
            rows.push(ui::row([ui::segmented("preset", &shown, current)]));
        }
        let streaming = streaming();
        rows.push(ui::row([ui::muted("Shares the screen or window you picked last (on Wayland, what the system's dialog picks). A high frame rate takes a fast connection and a strong computer.")]));
        if streaming {
            rows.push(ui::row([ui::muted("Restarting a share briefly stops it; on Wayland the system asks again what to share.")]));
        }
        rows.push(ui::end_buttons([ui::primary("golive", if streaming { "Restart live" } else { "Go live" })]));
        ui::dialog(ui::tree(rows));
    }

    fn draw_page(&self) {
        let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
        let mut rows = ui::group("Frame rate", [form(&["max_fps", "fps_presets"])]);
        rows.extend(ui::group("Resolutions", [form(&["show_480", "show_720", "show_1080", "show_1440", "show_source"])]));
        rows.extend(ui::group("Starting pick", [form(&["default_resolution", "default_fps", "remember"])]));
        rows.extend(ui::group("Button", [form(&["button"])]));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    /// Go live: stops a share that is running first, since Yapfast starts one only when none is.
    /// Either answer may come later (the first share asks the person; a busy window answers
    /// after a frame or two), and is then finished in [`Limitless::answered`].
    fn live(&mut self) {
        if self.starting || Resolution::parse(&self.resolution).is_none() {
            return;
        }
        if streaming() {
            self.starting = true;
            if let Some(answer) = stop_live().ask(&mut self.host, "stop") {
                self.stopped(&answer);
            }
            return;
        }
        self.start();
    }

    fn start(&mut self) {
        let Some(resolution) = Resolution::parse(&self.resolution) else {
            self.starting = false;
            return;
        };
        self.starting = true;
        if let Some(answer) = go_live(Some(resolution), Some(self.fps)).ask(&mut self.host, "golive") {
            self.went_live(&answer);
        }
    }

    /// The running share stopped, or didn't: then the new one isn't started.
    fn stopped(&mut self, answer: &HostReturn) {
        match answer {
            HostReturn::Denied { reason } | HostReturn::Error { message: reason } => {
                self.starting = false;
                ui::toast(&format!("Couldn't restart: {reason}"));
            }
            _ => self.start(),
        }
    }

    /// Yapfast's answer to Go live: the dialog closes on a share, and stays with a toast on a refusal.
    fn went_live(&mut self, answer: &HostReturn) {
        self.starting = false;
        match answer {
            HostReturn::Ok(_) => {
                if self.host.boolean("remember") {
                    self.host.put("last", &(self.resolution.clone(), self.fps));
                }
                self.dialog = false;
                ui::clear_slot("dialog");
            }
            HostReturn::Denied { reason } | HostReturn::Error { message: reason } => ui::toast(&format!("Couldn't go live: {reason}")),
            _ => {}
        }
    }

    fn widget(&mut self, id: &str, value: &str) {
        match id {
            "open" => {
                self.start_pick();
                self.dialog = true;
                self.draw_dialog();
            }
            "resolution" => {
                if let Some((value, _)) = self.offered().into_iter().find(|(_, label)| *label == value) {
                    self.resolution = value.to_owned();
                }
            }
            "fps" => {
                // Drawn again at once, so the field's number is the plugin's own: a
                // preset of the number it was drawn with leaves no typed number over it.
                if let Some(fps) = typed_fps(value, self.max_fps()) {
                    self.fps = fps;
                    self.draw_dialog();
                }
            }
            "golive" => self.live(),
            "preset" => {
                if let Some(fps) = value.split_whitespace().next().and_then(|n| n.parse::<u32>().ok()) {
                    self.fps = fps.clamp(1, self.max_fps());
                    self.draw_dialog();
                }
            }
            _ => {}
        }
    }
}

impl Plugin for Limitless {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        self.draw();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        for (tag, answer) in &answers.replies {
            match tag.as_str() {
                "stop" => self.stopped(answer),
                "golive" => self.went_live(answer),
                _ => {}
            }
        }
        if answers.touched() {
            self.draw();
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Widget { slot, id, value, .. } if matches!(slot.as_str(), "voice.panel" | "call.actions" | "dialog") => {
                self.widget(&id, &value)
            }
            Input::Widget { slot, id, .. } if slot == "settings.page" && id == "#opened" => self.draw_page(),
            Input::Dismissed { slot } if slot == "dialog" => self.dialog = false,
            _ => {}
        }
    }
}

yapfast_plugin!(Limitless);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_are_sorted_unique_and_within_the_max() {
        assert_eq!(presets("60, 15 30,60 ,200, 0, x", 120), vec![15, 30, 60]);
        assert_eq!(presets("15, 30, 144", 120), vec![15, 30]);
        assert_eq!(presets("30, 90", 60), vec![30]);
        assert!(presets("", 120).is_empty());
    }

    #[test]
    fn a_typed_rate_is_clamped_and_half_typed_waits() {
        assert_eq!(typed_fps("90", 120), Some(90));
        assert_eq!(typed_fps("500", 120), Some(120));
        assert_eq!(typed_fps("0", 120), Some(1));
        assert_eq!(typed_fps("144", 100), Some(100));
        assert_eq!(typed_fps("", 120), None);
        assert_eq!(typed_fps("-", 120), None);
    }
}
