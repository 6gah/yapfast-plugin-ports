//! Spotify Controls in the helper: the player above the account panel, as
//! Vencord's, its buttons and keybinds becoming Spotify calls, and
//! spotify_state redrawing it.
use ports_harness::{Fake, ok};
use serde_json::json;
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};

#[test]
fn controls_follow_spotify() {
    // After the pause the player's own state says paused, track and all.
    let still = Arc::new(AtomicBool::new(false));
    let still_answer = still.clone();
    let mut fake = Fake::new("spotify-controls")
        .setting("title", json!(true))
        .setting("panel", json!(true))
        .answer("spotify.now", move |_| ok(json!({ "playing": !still_answer.load(Ordering::SeqCst), "track": "Midnight City", "artists": ["M83"],
            "album": "Hurry Up, We're Dreaming", "album_art": "https://i.scdn.co/image/ab67616d0000b273", "uri": "spotify:track:6GyFP1nfCDB8lbD2bG0Hq9",
            "duration_ms": 243000, "position_ms": 61000, "shuffle": true, "repeat": "context", "volume": 50 })))
        .answer("spotify.play", |_| ok(json!(true)))
        .answer("spotify.pause", |_| ok(json!(true)))
        .answer("spotify.next", |_| ok(json!(true)))
        .answer("spotify.seek", |_| ok(json!(true)))
        .answer("spotify.volume", |_| ok(json!(true)))
        .answer("spotify.repeat", |_| ok(json!(true)))
        .answer("open.url", |_| ok(json!(true)))
        .start();
    let player = fake.slots["account.panel"].clone();
    let info = &player["rows"][0]["cells"][0];
    assert_eq!(info["text"], "Midnight City");
    assert_eq!(info["description"], "M83\nHurry Up, We're Dreaming");
    assert_eq!(info["src"], "https://i.scdn.co/image/ab67616d0000b273");
    assert!(player.to_string().contains("\"4:03\""), "the song's length under the seek bar");
    assert!(fake.slots["voice.panel"].to_string().contains("\"pause\""));
    assert_eq!(fake.last("window.set_title")["suffix"], "♪ Midnight City");
    fake.keep_drawings("spotify-controls");
    fake.click("account.panel", "toggle", "discord:1:9");
    assert_eq!(fake.methods().iter().filter(|m| *m == "spotify.pause").count(), 1);
    fake.input(json!({ "kind": "keybind", "action": "next" }));
    assert!(fake.methods().contains(&"spotify.next".to_owned()));
    fake.set_widget("account.panel", "seek", "120000", "discord:1:9");
    assert_eq!(fake.last("spotify.seek")["position_ms"], 120000);
    fake.click("account.panel", "repeat", "discord:1:9");
    assert_eq!(fake.last("spotify.repeat")["mode"], "track");
    fake.click("account.panel", "volume", "discord:1:9");
    fake.set_widget("account.panel", "volume.set", "70", "discord:1:9");
    assert_eq!(fake.last("spotify.volume")["percent"], 70);
    fake.click("account.panel", "song", "discord:1:9");
    assert_eq!(fake.last("open.url")["url"], "https://open.spotify.com/track/6GyFP1nfCDB8lbD2bG0Hq9");
    // BD's Share button copies the song's page.
    fake.change(json!({ "share": true }));
    assert!(fake.slots["account.panel"].to_string().contains("\"link\""), "Share shows");
    fake.click("account.panel", "share", "discord:1:9");
    assert_eq!(fake.last("clipboard.write")["text"], "https://open.spotify.com/track/6GyFP1nfCDB8lbD2bG0Hq9");
    assert_eq!(fake.toasts.last().unwrap(), "Song URL was copied to clipboard");
    let page = fake.slots["settings.page"].to_string();
    for words in ["Controls", "Player", "Buttons", "Elsewhere", "hide_disabled", "settings_form"] {
        assert!(page.contains(words), "{words}: {page}");
    }
    fake.keep_drawings("spotify-controls-page");
    // Vencord keeps the player while paused: the session's activity going is
    // a pause, so the song stays, with Play and a frozen bar.
    still.store(true, Ordering::SeqCst);
    fake.event("spotify_state", None, None, true, json!({ "playing": false }));
    let paused = fake.slots["account.panel"].to_string();
    assert!(paused.contains("Midnight City") && paused.contains("\"play\"") && !paused.contains("\"pause\""), "{paused}");
    assert!(paused.contains("\"4:03\""), "the bar stays: {paused}");
    fake.keep_drawings("spotify-controls-paused");
    fake.click("account.panel", "toggle", "discord:1:9");
    assert_eq!(fake.methods().iter().filter(|m| *m == "spotify.play").count(), 1);
    fake.assert_clean();
}

#[test]
fn premium_refusals_are_told() {
    let mut fake = Fake::new("spotify-controls")
        .answer("spotify.now", move |_| ok(json!({ "playing": true, "track": "x", "artists": [] })))
        .answer("spotify.next", |_| json!({ "error": { "message": "Spotify Premium is needed" } }))
        .start();
    fake.click("account.panel", "next", "discord:1:9");
    assert_eq!(fake.toasts.last().unwrap(), "Couldn't control Spotify: Spotify Premium is needed");
}

#[test]
fn a_start_before_the_link_asks_again_quietly() {
    use std::cell::Cell;
    use std::rc::Rc;
    // The first question comes before Discord has lent the Spotify link; the
    // second, after the timer, finds the paused song, which sends no change.
    let lent = Rc::new(Cell::new(false));
    let seen = lent.clone();
    let mut fake = Fake::new("spotify-controls")
        .answer("spotify.now", move |_| {
            if seen.get() {
                ok(json!({ "playing": false, "track": "Midnight City", "artists": ["M83"], "duration_ms": 243000, "position_ms": 1000 }))
            } else {
                json!({ "error": { "message": "this account has no Spotify linked in Discord" } })
            }
        })
        .start();
    assert!(fake.toasts.is_empty(), "a refusal nobody asked for isn't toasted");
    assert!(!fake.slots.contains_key("account.panel"));
    assert_eq!(fake.last("timers.after")["tag"], "now");
    lent.set(true);
    fake.tick("now");
    assert_eq!(fake.slots["account.panel"]["rows"][0]["cells"][0]["text"], "Midnight City");
}
