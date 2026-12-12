//! Spotify Crack in the helper: at start it tells Yapfast the original's three patches through
//! `spotify.set_overrides` (Premium always, the two switches as set), and again when a switch changes.
use ports_harness::{Fake, ok};
use serde_json::json;

#[test]
fn starts_with_premium_and_the_originals_defaults() {
    let fake = Fake::new("spotify-crack").answer("spotify.set_overrides", |_| ok(json!(true))).start();
    assert_eq!(
        fake.last("spotify.set_overrides"),
        json!({ "premium": true, "no_auto_pause": true, "keep_activity_on_idle": false })
    );
    assert!(fake.called_with("ui.toast").is_empty());
    fake.assert_clean();
}

#[test]
fn a_switch_changed_is_told_at_once() {
    let mut fake = Fake::new("spotify-crack")
        .setting("no_spotify_auto_pause", json!(false))
        .answer("spotify.set_overrides", |_| ok(json!(true)))
        .start();
    assert_eq!(fake.last("spotify.set_overrides")["no_auto_pause"], json!(false));
    fake.change(json!({ "keep_spotify_activity_on_idle": true }));
    assert_eq!(
        fake.last("spotify.set_overrides"),
        json!({ "premium": true, "no_auto_pause": false, "keep_activity_on_idle": true })
    );
    fake.assert_clean();
}
