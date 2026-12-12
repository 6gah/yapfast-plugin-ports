//! Disable Cameras in the helper: a camera that is on in the call goes off
//! (always, or only just after joining), and nothing else is touched.
use ports_harness::{Fake, ok};
use serde_json::json;

const ROOM: &str = "discord:1:9";

fn call(video: bool) -> serde_json::Value {
    call_in(video, "connected")
}

fn call_in(video: bool, phase: &str) -> serde_json::Value {
    json!({ "room": ROOM, "name": "Lounge", "phase": phase, "video": video,
        "people": [{ "id": "1", "name": "Me", "own": true, "video": video }, { "id": "2", "name": "Ada", "own": false, "video": true }] })
}

fn fake(mode: &str) -> Fake {
    Fake::new("disable-cameras").setting("mode", json!(mode)).setting("hide_others", json!(false)).answer("voice.set_camera", |_| ok(json!(true))).start()
}

#[test]
fn starts_with_no_settings() {
    let fake = Fake::new("disable-cameras").setting("hide_others", json!(false)).start();
    fake.assert_clean();
}

#[test]
fn a_camera_that_comes_on_goes_off_for_the_whole_call() {
    let mut fake = fake("always");
    fake.event("voice_state", Some(ROOM), None, true, call(false));
    assert!(fake.called_with("voice.set_camera").is_empty(), "camera already off: nothing asked");
    fake.clock_ms += 600_000;
    fake.event("voice_state", Some(ROOM), None, true, call(true));
    let asked = fake.called_with("voice.set_camera");
    assert_eq!(asked, vec![json!({ "on": false })]);
    fake.assert_clean();
}

#[test]
fn others_cameras_are_left_alone_and_leaving_is_quiet() {
    let mut fake = fake("always");
    fake.event("voice_state", Some(ROOM), None, false, call(false));
    fake.event("voice_state", None, None, true, json!({ "room": null, "people": [] }));
    assert!(fake.called_with("voice.set_camera").is_empty());
    fake.assert_clean();
}

#[test]
fn join_mode_turns_it_off_only_just_after_joining() {
    let mut fake = Fake::new("disable-cameras").setting("mode", json!("join")).setting("join_seconds", json!(5)).answer("voice.set_camera", |_| ok(json!(true))).start();
    fake.event("voice_state", Some(ROOM), None, true, call_in(true, "connecting"));
    assert_eq!(fake.called_with("voice.set_camera").len(), 1, "camera on at the join goes off");
    fake.clock_ms += 60_000;
    fake.event("voice_state", Some(ROOM), None, true, call(true));
    assert_eq!(fake.called_with("voice.set_camera").len(), 1, "turned on later by you: left on");
    fake.event("voice_state", None, None, true, json!({ "room": null, "people": [] }));
    fake.event("voice_state", Some("discord:1:10"), None, true, call_in(true, "connecting"));
    assert_eq!(fake.called_with("voice.set_camera").len(), 2, "a new call starts the window again");
    fake.assert_clean();
}

#[test]
fn a_refused_request_is_quiet() {
    let mut fake = Fake::new("disable-cameras").answer("voice.set_camera", |_| json!({ "error": "not in a call" })).start();
    fake.event("voice_state", Some(ROOM), None, true, call(true));
    fake.assert_clean();
}

#[test]
fn join_mode_leaves_a_call_that_was_already_up_when_the_plugin_started() {
    let mut fake = Fake::new("disable-cameras").setting("mode", json!("join")).setting("join_seconds", json!(5)).answer("voice.set_camera", |_| ok(json!(true))).start();
    fake.event("voice_state", Some(ROOM), None, true, call(true));
    assert!(fake.called_with("voice.set_camera").is_empty(), "enabled mid-call: not a join, camera left on");
    fake.assert_clean();
}

#[test]
fn the_first_switch_off_in_a_call_says_why_once() {
    let mut fake = fake("always");
    fake.event("voice_state", Some(ROOM), None, true, call(true));
    fake.clock_ms += 5_000;
    fake.event("voice_state", Some(ROOM), None, true, call(true));
    assert_eq!(fake.called_with("voice.set_camera").len(), 2);
    assert_eq!(fake.toasts, vec!["Disable Cameras turned your camera off".to_owned()], "said once per call");
    fake.assert_clean();
}

#[test]
fn hiding_other_peoples_cameras_is_on_to_start_with_and_your_own_is_left_alone() {
    let mut fake = fake("always");
    fake.event("voice_state", Some(ROOM), None, true, call(false));
    assert!(fake.called_with("voice.hide_video").is_empty(), "switched off here");
    let mut alone = Fake::new("disable-cameras").answer("voice.hide_video", |_| ok(json!(true))).answer("voice.set_camera", |_| ok(json!(true))).start();
    assert_eq!(alone.called_with("voice.hide_video"), vec![json!({ "all": true, "people": [] })], "on by default, as the original");
    alone.event("voice_state", Some(ROOM), None, true, call(true));
    assert!(alone.called_with("voice.set_camera").is_empty(), "your own camera is left alone by default");
    let mut hiding = Fake::new("disable-cameras").setting("hide_others", json!(true)).answer("voice.hide_video", |_| ok(json!(true))).start();
    assert_eq!(hiding.called_with("voice.hide_video"), vec![json!({ "all": true, "people": [] })]);
    hiding.change(json!({ "hide_others": false }));
    assert_eq!(hiding.called_with("voice.hide_video").last(), Some(&json!({ "all": false, "people": [] })), "shown again");
    hiding.assert_clean();
}
