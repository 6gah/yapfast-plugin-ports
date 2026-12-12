//! Shortcut Screenshare Screen in the helper: each key starts, stops or switches a share through
//! `voice.go_live` and `voice.stop_live` with the settings' source and sound, says what the original says
//! in toasts, and does nothing outside a call.
use ports_harness::{Fake, denied, ok};
use serde_json::{Value, json};
use std::cell::Cell;
use std::rc::Rc;

const ROOM: &str = "discord:1:9";

/// A fake whose `voice.state` answers a call that is connected and sharing or not, as `streaming` says now.
fn builder(streaming: Rc<Cell<bool>>, in_call: bool) -> ports_harness::Builder {
    Fake::new("shortcut-screenshare-screen")
        .answer("voice.go_live", |_| ok(json!(true)))
        .answer("voice.stop_live", |_| ok(json!(true)))
        .answer("voice.state", move |_| {
            if in_call { ok(json!({ "room": ROOM, "phase": "connected", "streaming": streaming.get() })) } else { ok(json!({ "room": null })) }
        })
}

fn key(fake: &mut Fake, action: &str) {
    fake.input(json!({ "kind": "keybind", "action": action }));
}

fn start(streaming: bool) -> (Fake, Rc<Cell<bool>>) {
    let flag = Rc::new(Cell::new(streaming));
    (builder(flag.clone(), true).start(), flag)
}

#[test]
fn starts_with_no_settings() {
    let (fake, _) = start(false);
    fake.assert_clean();
}

#[test]
fn the_screen_key_shares_the_screen_with_sound() {
    let (mut fake, _) = start(false);
    key(&mut fake, "stream_screen");
    assert_eq!(fake.called_with("voice.go_live"), vec![json!({ "source": { "kind": "screen" }, "audio": "all" })]);
    assert_eq!(fake.toasts, vec!["Screenshare started!".to_owned()]);
    fake.assert_clean();
}

#[test]
fn the_default_display_and_the_audio_setting_are_passed_on() {
    let flag = Rc::new(Cell::new(false));
    let mut fake = builder(flag, true).setting("screen_to_stream", json!(" HDMI ")).setting("share_audio", json!(false)).start();
    key(&mut fake, "stream_screen");
    assert_eq!(fake.called_with("voice.go_live"), vec![json!({ "source": { "kind": "screen", "name": "HDMI" }, "audio": "off" })]);
}

#[test]
fn the_device_key_shares_the_default_camera() {
    let flag = Rc::new(Cell::new(false));
    let mut fake = builder(flag, true).setting("device_to_stream", json!("Capture")).start();
    key(&mut fake, "stream_device");
    assert_eq!(fake.called_with("voice.go_live"), vec![json!({ "source": { "kind": "camera", "name": "Capture" } })]);
}

#[test]
fn the_game_key_shares_the_running_games_window() {
    let (mut fake, _) = start(false);
    key(&mut fake, "stream_game");
    assert!(fake.called_with("voice.go_live").is_empty(), "no game runs");
    assert_eq!(fake.toasts, vec!["No available sources to start stream with for type game!".to_owned()]);
    fake.event("game_start", None, None, true, json!({ "name": "Doom", "started_ms": 1 }));
    key(&mut fake, "stream_game");
    assert_eq!(fake.called_with("voice.go_live"), vec![json!({ "source": { "kind": "window", "name": "Doom" }, "audio": "window" })]);
    fake.event("game_stop", None, None, true, json!({ "name": "Doom" }));
    key(&mut fake, "stream_game");
    assert_eq!(fake.called_with("voice.go_live").len(), 1, "the game is gone again");
}

#[test]
fn no_call_means_no_share() {
    let mut fake = builder(Rc::new(Cell::new(false)), false).start();
    key(&mut fake, "stream_screen");
    assert!(fake.called_with("voice.go_live").is_empty());
    assert_eq!(fake.toasts, vec!["No active call to start screenshare!".to_owned()]);
}

#[test]
fn a_key_while_sharing_stops_by_default() {
    let (mut fake, _) = start(true);
    key(&mut fake, "stream_screen");
    assert_eq!(fake.called_with("voice.stop_live").len(), 1);
    assert!(fake.called_with("voice.go_live").is_empty());
    assert_eq!(fake.toasts, vec!["Screenshare stopped!".to_owned()]);
}

#[test]
fn a_key_while_sharing_switches_the_source_when_asked() {
    let flag = Rc::new(Cell::new(false));
    let mut fake = builder(flag.clone(), true).setting("behavior_if_streaming", json!("toggle_source")).start();
    key(&mut fake, "stream_screen");
    flag.set(true);
    // The same kind again goes to its other: screen to game, which needs a running game.
    key(&mut fake, "stream_screen");
    assert_eq!(fake.toasts.last().map(String::as_str), Some("No available sources to switch to for type game!"));
    // Another kind goes to that kind.
    key(&mut fake, "stream_device");
    assert_eq!(fake.called_with("voice.go_live").last(), Some(&json!({ "source": { "kind": "camera" } })));
    assert_eq!(fake.toasts.last().map(String::as_str), Some("Screenshare source switched to device!"));
    assert!(fake.called_with("voice.stop_live").is_empty());
}

#[test]
fn the_stop_key_stops_or_warns() {
    let (mut fake, flag) = start(false);
    key(&mut fake, "stream_stop");
    assert!(fake.called_with("voice.stop_live").is_empty());
    assert_eq!(fake.toasts, vec!["No active screenshare to stop!".to_owned()]);
    flag.set(true);
    key(&mut fake, "stream_stop");
    assert_eq!(fake.called_with("voice.stop_live").len(), 1);
    assert_eq!(fake.toasts.last().map(String::as_str), Some("Screenshare stopped!"));
}

#[test]
fn the_switch_key_goes_screen_to_game_to_screen() {
    let (mut fake, flag) = start(false);
    key(&mut fake, "toggle_switch_source");
    assert_eq!(fake.toasts, vec!["No active screenshare to switch source on!".to_owned()]);
    key(&mut fake, "stream_screen");
    flag.set(true);
    fake.event("game_start", None, None, true, json!({ "name": "Doom" }));
    key(&mut fake, "toggle_switch_source");
    assert_eq!(fake.called_with("voice.go_live").last(), Some(&json!({ "source": { "kind": "window", "name": "Doom" }, "audio": "window" })));
    assert_eq!(fake.toasts.last().map(String::as_str), Some("Screenshare source switched to game!"));
    key(&mut fake, "toggle_switch_source");
    assert_eq!(fake.called_with("voice.go_live").last(), Some(&json!({ "source": { "kind": "screen" }, "audio": "all" })));
    assert_eq!(fake.toasts.last().map(String::as_str), Some("Screenshare source switched to screen!"));
}

#[test]
fn the_audio_key_flips_the_setting_and_updates_the_share() {
    let (mut fake, flag) = start(false);
    key(&mut fake, "toggle_share_audio");
    assert_eq!(fake.toasts, vec!["No active screenshare to update!".to_owned(), "Stream Audio sharing disabled!".to_owned()]);
    key(&mut fake, "stream_screen");
    flag.set(true);
    key(&mut fake, "toggle_share_audio");
    assert_eq!(fake.called_with("voice.go_live").last(), Some(&json!({ "source": { "kind": "screen" }, "audio": "all" })));
    assert_eq!(fake.toasts.last().map(String::as_str), Some("Stream Audio sharing enabled!"));
}

#[test]
fn toasts_can_be_turned_off() {
    let flag = Rc::new(Cell::new(false));
    let mut fake = builder(flag, true).setting("show_toast", json!(false)).start();
    key(&mut fake, "stream_screen");
    assert_eq!(fake.called_with("voice.go_live").len(), 1);
    assert!(fake.toasts.is_empty());
}

#[test]
fn a_refused_share_says_why_even_with_toasts_off() {
    let flag = Rc::new(Cell::new(false));
    let mut fake = builder(flag, true).setting("show_toast", json!(false)).answer("voice.go_live", |_| denied("not allowed")).start();
    key(&mut fake, "stream_screen");
    assert_eq!(fake.toasts, vec!["Couldn't start the share: not allowed".to_owned()]);
}

#[test]
fn a_source_that_is_not_there_says_what_the_original_says() {
    let flag = Rc::new(Cell::new(false));
    let mut fake = builder(flag, true).answer("voice.go_live", |_| json!({ "error": { "message": "no such camera" } })).start();
    key(&mut fake, "stream_device");
    assert_eq!(fake.toasts, vec!["No available sources to start stream with for type device!".to_owned()]);
}

#[test]
fn the_settings_page_draws_every_setting() {
    let (mut fake, _) = start(false);
    let page = fake.slots.get("settings.page").map(Value::to_string).unwrap_or_default();
    for word in ["screen_to_stream", "device_to_stream", "share_audio", "behavior_if_streaming", "show_toast", "Open keybinds"] {
        assert!(page.contains(word), "{word} missing");
    }
    fake.assert_clean();
}
