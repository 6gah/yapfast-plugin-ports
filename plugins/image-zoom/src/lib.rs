//! Image Zoom: the picture viewer zooms with the mouse wheel.
//!
//! Re-implemented from the behaviour of Vencord's ImageZoom (GPL-3.0, Aria);
//! no code of it is used. Yapfast's viewer does the zooming itself
//! (`ui.media_options`): this plugin only says whether the wheel zooms, how
//! fast, how far and which way. A choice that is Yapfast's own (0.5 speed,
//! 10 times) is still sent, since the first plugin to set a field wins it.

use kit::Host;
use kit::media::MediaOptions;
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct ImageZoom {
    host: Host,
}

/// What the settings ask of the viewer; all unset when the wheel zoom is off.
/// `invert` keeps the original's meaning (on: wheel up zooms in). The host's
/// `invert_scroll` is the other way (on: wheel up zooms out), so it is sent flipped.
pub fn options(wheel: bool, invert: bool, speed: f64, most: f64) -> MediaOptions {
    if !wheel {
        return MediaOptions::new();
    }
    MediaOptions::new().viewer_zoom(true).invert_scroll(!invert).zoom_speed(speed).max_zoom(most)
}

impl ImageZoom {
    fn apply(&self) {
        // A refused call is quiet: the viewer simply stays as Yapfast has it.
        options(
            self.host.boolean("wheel_zoom"),
            self.host.boolean("invert_scroll"),
            self.host.number("zoom_speed"),
            self.host.number("max_zoom"),
        )
        .send();
    }
}

impl Plugin for ImageZoom {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        self.apply();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        if self.host.absorb(ctx).touched() {
            self.apply();
        }
    }
}

yapfast_plugin!(ImageZoom);

#[cfg(test)]
mod tests {
    use super::options;
    use yapfast_pdk::json::{self, Value, json};

    fn payload(wheel: bool, invert: bool, speed: f64, most: f64) -> Value {
        json::to_value(options(wheel, invert, speed, most)).unwrap()
    }

    #[test]
    fn manifest_parses() {
        let manifest: Value = json::from_str(super::MANIFEST).expect("the manifest is JSON");
        assert!(manifest["settings"].is_array());
    }

    #[test]
    fn every_setting_sets_its_field() {
        assert_eq!(
            payload(true, true, 2.0, 20.0),
            json!({ "viewer_zoom": true, "invert_scroll": false, "zoom_speed": 2.0, "max_zoom": 20.0 })
        );
        assert_eq!(payload(true, false, 0.5, 10.0)["invert_scroll"], json!(true));
    }

    #[test]
    fn off_sets_nothing_and_numbers_are_clamped() {
        assert_eq!(payload(false, true, 2.0, 20.0), json!({}));
        assert_eq!(payload(true, true, 99.0, 0.0)["zoom_speed"], json!(5.0));
        assert_eq!(payload(true, true, 99.0, 0.0)["max_zoom"], json!(1.0));
    }
}
