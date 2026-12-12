//! Spotify Crack: free listen along, no auto-pausing in voice chat, and the activity kept while idling.
//!
//! Re-implemented from the behaviour of Vencord's SpotifyCrack (GPL-3.0-or-later, Cyn and Nuckyz); no code of it is
//! used. The original patches Discord's client in three places, and Yapfast does the same three things through
//! `spotify.set_overrides`: Discord's Premium check before a Listen Along passes (always, as the original's first patch
//! has no switch; the play still goes to Spotify, which decides), Discord's pause of Spotify after 30 seconds of
//! talking in voice is off while `no_spotify_auto_pause` is on, and the song stays shown while idle while
//! `keep_spotify_activity_on_idle` is on.

use kit::Host;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// Discord's Spotify rules, as the original's patches change them.
const SET_OVERRIDES: &str = "spotify.set_overrides";

#[derive(Default)]
struct SpotifyCrack {
    host: Host,
}

/// The overrides for the two switches: Premium always, as the original.
fn overrides(no_auto_pause: bool, keep_activity_on_idle: bool) -> Value {
    json!({
        "premium": true,
        "no_auto_pause": no_auto_pause,
        "keep_activity_on_idle": keep_activity_on_idle,
    })
}

impl SpotifyCrack {
    /// Tells Yapfast the switches as they stand.
    fn apply(&mut self) {
        let payload = overrides(
            self.host.boolean("no_spotify_auto_pause"),
            self.host.boolean("keep_spotify_activity_on_idle"),
        );
        let _ = self.host.ask(SET_OVERRIDES, payload, "overrides");
    }
}

impl Plugin for SpotifyCrack {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.apply();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        if self.host.absorb(ctx).touched() {
            self.apply();
        }
    }
}

yapfast_plugin!(SpotifyCrack);

#[cfg(test)]
mod tests {
    use yapfast_pdk::json::{Value, from_str, json};

    #[test]
    fn manifest_keeps_the_originals_two_switches_and_nothing_more() {
        let manifest: Value = from_str(super::MANIFEST).expect("the manifest is JSON");
        let settings = manifest["settings"].as_array().unwrap();
        let keys: Vec<&str> = settings.iter().map(|s| s["key"].as_str().unwrap()).collect();
        assert_eq!(keys, ["no_spotify_auto_pause", "keep_spotify_activity_on_idle"]);
        let labels: Vec<&str> = settings.iter().map(|s| s["label"].as_str().unwrap()).collect();
        assert_eq!(labels, ["Disable Spotify auto-pause", "Keep Spotify activity playing when idling"]);
        let defaults: Vec<&Value> = settings.iter().map(|s| &s["default"]).collect();
        assert_eq!(defaults, [&json!(true), &json!(false)], "the original's defaults");
        assert!(manifest.get("menus").is_none(), "the original adds no menu row");
        assert_eq!(manifest["permissions"]["capabilities"], json!(["spotify.overrides"]));
    }

    #[test]
    fn premium_is_always_on_and_the_switches_follow_the_settings() {
        assert_eq!(
            super::overrides(true, false),
            json!({ "premium": true, "no_auto_pause": true, "keep_activity_on_idle": false })
        );
        assert_eq!(super::overrides(false, true)["keep_activity_on_idle"], json!(true));
    }
}
