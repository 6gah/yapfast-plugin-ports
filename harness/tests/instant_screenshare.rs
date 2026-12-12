//! Instant Screenshare in the helper: joining a call starts a share through `voice.go_live`, once per call;
//! every setting changes what is asked; the key starts and stops a share; the scope limits where; errors are quiet
//! at start-up and said once when a share is refused.
use ports_harness::{Fake, denied, ok, pending};
use serde_json::{Value, json};

const ROOM: &str = "discord:1:9";

fn call(room: Option<&str>, phase: &str, streaming: bool) -> Value {
    match room {
        Some(room) => json!({ "room": room, "name": "Lounge", "phase": phase, "streaming": streaming, "people": [] }),
        None => json!({ "room": null, "people": [] }),
    }
}

fn new() -> ports_harness::Builder {
    Fake::new("instant-screenshare").answer("voice.go_live", |_| ok(json!(true))).answer("voice.stop_live", |_| ok(json!(true)))
}

fn fake() -> Fake {
    new().start()
}

/// A fake that has already heard one voice_state (outside a call), so the next join is a real join.
fn ready(builder: ports_harness::Builder) -> Fake {
    let mut fake = builder.start();
    fake.event("voice_state", None, None, true, call(None, "", false));
    fake
}

fn join(fake: &mut Fake, room: &str, streaming: bool) {
    fake.event("voice_state", Some(room), None, true, call(Some(room), "connected", streaming));
}

#[test]
fn starts_with_no_settings() {
    let fake = fake();
    fake.assert_clean();
}

#[test]
fn joining_a_call_starts_a_share_once_until_you_leave() {
    let mut fake = ready(new());
    fake.event("voice_state", Some(ROOM), None, true, call(Some(ROOM), "joining", false));
    assert!(fake.called_with("voice.go_live").is_empty(), "not before the call is connected");
    join(&mut fake, ROOM, false);
    assert_eq!(fake.called_with("voice.go_live"), vec![json!({})], "the last pick, the last quality");
    join(&mut fake, ROOM, false);
    assert_eq!(fake.called_with("voice.go_live").len(), 1, "once per call");
    fake.event("voice_state", None, None, true, call(None, "", false));
    join(&mut fake, "discord:1:10", false);
    assert_eq!(fake.called_with("voice.go_live").len(), 2, "a new call starts again");
    fake.assert_clean();
}

#[test]
fn a_call_that_was_up_when_the_plugin_started_is_not_a_join() {
    let mut fake = fake();
    join(&mut fake, ROOM, false);
    assert!(fake.called_with("voice.go_live").is_empty());
    fake.assert_clean();
}

#[test]
fn a_share_already_running_is_stopped_as_the_original_does() {
    let mut fake = ready(new());
    join(&mut fake, ROOM, true);
    assert!(fake.called_with("voice.go_live").is_empty());
    assert_eq!(fake.called_with("voice.stop_live").len(), 1);
}

#[test]
fn a_stage_channel_never_starts_a_share() {
    let mut fake = ready(new().answer("rooms.list", |_| ok(json!([{ "room": ROOM, "kind": "stage", "name": "Stage" }]))));
    join(&mut fake, ROOM, false);
    assert!(fake.called_with("voice.go_live").is_empty());
    fake.assert_clean();
}

#[test]
fn the_switch_turns_the_automatic_start_off() {
    let mut fake = ready(new().setting("instant_screenshare", json!(false)));
    join(&mut fake, ROOM, false);
    assert!(fake.called_with("voice.go_live").is_empty());
    fake.assert_clean();
}

#[test]
fn quality_settings_are_passed_on() {
    let mut fake = ready(new().setting("resolution", json!("720")).setting("fps", json!(144)));
    join(&mut fake, ROOM, false);
    assert_eq!(fake.called_with("voice.go_live"), vec![json!({ "resolution": "720", "fps": 120 })]);
}

#[test]
fn source_resolution_and_a_set_rate() {
    let mut fake = ready(new().setting("resolution", json!("source")).setting("fps", json!(30)));
    join(&mut fake, ROOM, false);
    assert_eq!(fake.called_with("voice.go_live"), vec![json!({ "resolution": "source", "fps": 30 })]);
}

#[test]
fn a_chosen_source_and_sound_are_passed_on() {
    let mut fake = ready(new().setting("source_kind", json!("window")).setting("source_name", json!(" Game ")).setting("audio", json!("window")));
    join(&mut fake, ROOM, false);
    assert_eq!(fake.called_with("voice.go_live"), vec![json!({ "source": { "kind": "window", "name": "Game" }, "audio": "window" })]);
    let mut screen = ready(new().setting("source_kind", json!("screen")).setting("audio", json!("off")));
    join(&mut screen, ROOM, false);
    assert_eq!(screen.called_with("voice.go_live"), vec![json!({ "source": { "kind": "screen" }, "audio": "off" })]);
}

#[test]
fn the_scope_limits_where_a_share_starts() {
    let scope = |allow: bool| json!({ "allow": allow, "servers": [{ "id": "1", "name": "Guild" }], "channels": [] });
    let mut fake = ready(new().stored("scope", scope(false)));
    join(&mut fake, ROOM, false);
    assert!(fake.called_with("voice.go_live").is_empty(), "a listed server is left out");
    let mut fake = ready(new().stored("scope", scope(true)));
    join(&mut fake, ROOM, false);
    assert_eq!(fake.called_with("voice.go_live").len(), 1, "a listed server is the only one");
    fake.event("voice_state", None, None, true, call(None, "", false));
    join(&mut fake, "discord:2:9", false);
    assert_eq!(fake.called_with("voice.go_live").len(), 1, "another server is left out");
}

#[test]
fn the_key_starts_and_stops_a_share() {
    let mut fake = ready(new().setting("keybind_screenshare", json!(true)).setting("instant_screenshare", json!(false)).answer("voice.state", |_| ok(json!({ "streaming": false }))));
    fake.input(json!({ "kind": "keybind", "action": "share" }));
    assert_eq!(fake.called_with("voice.go_live").len(), 1);
    let mut fake = ready(new().setting("keybind_screenshare", json!(true)).answer("voice.state", |_| ok(json!({ "streaming": true }))));
    fake.input(json!({ "kind": "keybind", "action": "share" }));
    assert_eq!(fake.called_with("voice.stop_live").len(), 1);
    assert!(fake.called_with("voice.go_live").is_empty());
}

#[test]
fn the_key_explains_while_its_setting_is_off() {
    let mut fake = ready(new().answer("voice.state", |_| ok(json!({ "streaming": false }))));
    fake.input(json!({ "kind": "keybind", "action": "share" }));
    assert!(fake.called_with("voice.go_live").is_empty());
    assert_eq!(fake.toasts, vec!["Turn on \"Use a key to start and stop a share\" in Instant Screenshare's settings".to_owned()]);
    fake.assert_clean();
}

#[test]
fn the_toggle_key_turns_the_automatic_start_on_and_off() {
    let mut fake = ready(new());
    fake.input(json!({ "kind": "keybind", "action": "toggle" }));
    join(&mut fake, ROOM, false);
    assert!(fake.called_with("voice.go_live").is_empty(), "off now");
    fake.event("voice_state", None, None, true, call(None, "", false));
    fake.input(json!({ "kind": "keybind", "action": "toggle" }));
    join(&mut fake, ROOM, false);
    assert_eq!(fake.called_with("voice.go_live").len(), 1, "on again");
    assert_eq!(fake.toasts, vec!["Instant Screenshare is off".to_owned(), "Instant Screenshare is on".to_owned()]);
    fake.assert_clean();
}

#[test]
fn a_refused_share_says_why_once() {
    let mut fake = ready(new().answer("voice.go_live", |_| denied("nothing to share")));
    join(&mut fake, ROOM, false);
    assert_eq!(fake.toasts, vec!["Couldn't start the share: nothing to share".to_owned()]);
    join(&mut fake, ROOM, false);
    assert_eq!(fake.toasts.len(), 1);
}

#[test]
fn the_settings_page_draws_every_setting_and_the_scope() {
    let mut fake = fake();
    fake.set_widget("settings.page", "#opened", "", "");
    let page = fake.slots.get("settings.page").map(|v| v.to_string()).unwrap_or_default();
    for word in ["instant_screenshare", "resolution", "fps", "keybind_screenshare", "Where a share starts"] {
        assert!(page.contains(word), "{word} missing");
    }
    fake.assert_clean();
}

/// The first share asks the person, so Yapfast answers `voice.go_live` late. 1.0.2 dropped that
/// answer: a refusal said nothing, and a second press meanwhile asked for a second share.
#[test]
fn a_share_answered_later_is_finished_when_it_comes() {
    let mut fake = ready(new().setting("keybind_screenshare", json!(true)).setting("instant_screenshare", json!(false)).answer("voice.state", |_| ok(json!({ "streaming": false }))).answer("voice.go_live", |_| pending("share")));
    fake.input(json!({ "kind": "keybind", "action": "share" }));
    assert_eq!(fake.waiting("voice.go_live").len(), 1);
    fake.input(json!({ "kind": "keybind", "action": "share" }));
    assert_eq!(fake.called_with("voice.go_live").len(), 1, "a second press while the first is on its way asks for nothing");
    fake.finish("voice.go_live", denied("you said no"));
    assert_eq!(fake.toasts, vec!["Couldn't start the share: you said no".to_owned()]);
    fake.input(json!({ "kind": "keybind", "action": "share" }));
    assert_eq!(fake.called_with("voice.go_live").len(), 2, "after the answer a press starts one again");
    fake.assert_clean();
}

#[test]
fn a_share_on_joining_answered_later_is_quiet_when_it_starts() {
    let mut fake = ready(new().answer("voice.go_live", |_| pending("share")));
    join(&mut fake, ROOM, false);
    assert_eq!(fake.waiting("voice.go_live").len(), 1);
    fake.finish("voice.go_live", ok(json!(true)));
    assert!(fake.toasts.is_empty(), "{:?}", fake.toasts);
    fake.assert_clean();
}
