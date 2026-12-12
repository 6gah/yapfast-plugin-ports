//! Toggle Video Bind in the helper: the bound key turns the camera on when it is off and off when
//! it is on, says so only when asked, and is quiet and harmless outside a call.
use ports_harness::{Fake, ok, pending};
use serde_json::{Value, json};

const ROOM: &str = "discord:1:9";

fn call(video: bool) -> Value {
    json!({ "room": ROOM, "name": "Lounge", "phase": "connected", "video": video,
        "people": [{ "id": "1", "name": "Me", "own": true, "video": video }, { "id": "2", "name": "Ada", "own": false, "video": true }] })
}

fn fake(state: Value) -> Fake {
    Fake::new("toggle-video-bind")
        .answer("voice.state", move |_| ok(state.clone()))
        .answer("voice.set_camera", |_| ok(json!(true)))
        .start()
}

fn press(fake: &mut Fake) {
    fake.input(json!({ "kind": "keybind", "action": "toggle_camera" }));
}

#[test]
fn starts_with_no_settings() {
    let fake = Fake::new("toggle-video-bind").start();
    assert!(fake.called_with("voice.set_camera").is_empty());
    fake.assert_clean();
}

#[test]
fn a_camera_that_is_off_goes_on() {
    let mut fake = fake(call(false));
    press(&mut fake);
    assert_eq!(fake.called_with("voice.set_camera"), vec![json!({ "on": true })]);
    assert!(fake.toasts.is_empty(), "silent unless asked: {:?}", fake.toasts);
    fake.assert_clean();
}

#[test]
fn a_camera_that_is_on_goes_off_and_others_cameras_do_not_count() {
    let mut fake = fake(call(true));
    press(&mut fake);
    assert_eq!(fake.called_with("voice.set_camera"), vec![json!({ "on": false })]);
    // Only Ada's camera is on: ours is off, so the key turns it on.
    let mut fake = self::fake(json!({ "room": ROOM, "people": [{ "own": true, "video": false }, { "own": false, "video": true }] }));
    press(&mut fake);
    assert_eq!(fake.called_with("voice.set_camera"), vec![json!({ "on": true })]);
}

#[test]
fn pressing_twice_flips_back_with_the_new_state() {
    let mut fake = fake(call(true));
    press(&mut fake);
    press(&mut fake);
    assert_eq!(fake.called_with("voice.set_camera").len(), 2);
}

#[test]
fn an_unknown_key_action_does_nothing() {
    let mut fake = fake(call(false));
    fake.input(json!({ "kind": "keybind", "action": "something_else" }));
    assert!(fake.called_with("voice.state").is_empty() && fake.called_with("voice.set_camera").is_empty());
    fake.assert_clean();
}

#[test]
fn say_result_toasts_the_new_state() {
    let mut fake = Fake::new("toggle-video-bind")
        .setting("say_result", json!(true))
        .answer("voice.state", |_| ok(call(false)))
        .answer("voice.set_camera", |_| ok(json!(true)))
        .start();
    press(&mut fake);
    assert_eq!(fake.toasts, ["Camera on"]);
}

#[test]
fn outside_a_call_it_says_so_once_per_press_and_asks_for_nothing() {
    let mut fake = fake(json!({ "room": null, "people": [] }));
    press(&mut fake);
    assert!(fake.called_with("voice.set_camera").is_empty());
    assert_eq!(fake.toasts, ["Join a call to turn a camera on"]);
    let mut quiet = Fake::new("toggle-video-bind")
        .setting("say_no_call", json!(false))
        .answer("voice.state", |_| ok(json!({ "room": null })))
        .start();
    press(&mut quiet);
    assert!(quiet.toasts.is_empty() && quiet.called_with("voice.set_camera").is_empty());
    quiet.assert_clean();
}

#[test]
fn a_failed_camera_call_is_quiet() {
    let mut fake = Fake::new("toggle-video-bind")
        .setting("say_result", json!(true))
        .answer("voice.state", |_| ok(call(false)))
        .answer("voice.set_camera", |_| json!({ "error": { "message": "not in a call" } }))
        .start();
    press(&mut fake);
    assert!(fake.toasts.is_empty(), "{:?}", fake.toasts);
}

/// The first camera asks the person, so Yapfast answers `voice.set_camera` late; the result is
/// said when the answer comes.
#[test]
fn a_camera_answered_later_is_said_when_it_comes() {
    let mut fake = Fake::new("toggle-video-bind")
        .setting("say_result", json!(true))
        .answer("voice.state", |_| ok(call(false)))
        .answer("voice.set_camera", |_| pending("camera"))
        .start();
    press(&mut fake);
    assert_eq!(fake.waiting("voice.set_camera"), vec![json!({ "on": true })]);
    assert!(fake.toasts.is_empty());
    fake.finish("voice.set_camera", ok(json!(true)));
    assert_eq!(fake.toasts, ["Camera on"]);
    fake.assert_clean();
}
