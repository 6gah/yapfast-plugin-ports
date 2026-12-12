//! Better Volume in the helper: a person's menu opens a number dialog for their
//! voice or their stream, a typed number is set at once and kept, a saved
//! number is set again when they are in a call, and the setting turns that off.
use ports_harness::{Fake, ok, words};
use serde_json::{Value, json};

const ROOM: &str = "discord:1:9";
const ADA: &str = "1400000000000000012";

fn person(id: &str, name: &str, own: bool, streaming: bool) -> Value {
    json!({ "id": id, "name": name, "own": own, "muted": false, "deafened": false, "speaking": false, "streaming": streaming, "video": false })
}

fn call(streaming: bool) -> Value {
    json!({ "room": ROOM, "name": "Lounge", "phase": "connected", "people": [person("1400000000000000001", "Me", true, false), person(ADA, "Ada", false, streaming)] })
}

/// Yapfast's levels: 100 for a voice, 54 for a stream, unless the answer is changed.
fn levels(voice: u16, stream: u16) -> impl FnMut(&Value) -> Value + 'static {
    move |payload| ok(json!({ "percent": if payload["stream"].as_bool() == Some(true) { stream } else { voice }, "muted": false }))
}

fn fake() -> Fake {
    Fake::new("better-volume").answer("voice.person_volume", levels(100, 54)).answer("voice.state", |_| ok(call(false))).start()
}

fn sets(fake: &Fake) -> Vec<Value> {
    fake.called_with("voice.set_person_volume")
}

#[test]
fn starts_quietly() {
    let fake = Fake::new("better-volume").start();
    assert!(fake.slots.is_empty() && sets(&fake).is_empty());
    fake.assert_clean();
}

#[test]
fn the_menu_opens_a_number_dialog_and_a_typed_value_is_set_and_kept() {
    let mut fake = fake();
    fake.menu("user", ADA);
    let dialog = words(&fake.slots["dialog"]);
    assert!(dialog.contains("User Volume") && dialog.contains("Ada") && dialog.contains("Volume (%)"), "{dialog}");
    assert_eq!(fake.last("ui.open_dialog")["subject"], ADA);
    fake.set_widget("dialog", "percent", "250", ADA);
    assert_eq!(sets(&fake).last().unwrap(), &json!({ "person": ADA, "stream": false, "percent": 250 }));
    assert_eq!(fake.storage["saved"], json!({ ADA: { "user": 250 } }));
    // Over the top is Yapfast's 400; a half-typed field changes nothing.
    fake.set_widget("dialog", "percent", "9999", ADA);
    assert_eq!(sets(&fake).last().unwrap()["percent"], 400);
    let before = sets(&fake).len();
    fake.set_widget("dialog", "percent", "", ADA);
    assert_eq!(sets(&fake).len(), before);
    fake.click("dialog", "done", ADA);
    assert!(!fake.slots.contains_key("dialog"));
    fake.assert_clean();
}

#[test]
fn the_stream_has_its_own_number_and_reset_goes_back_to_normal() {
    let mut fake = fake();
    fake.menu("stream", ADA);
    assert!(words(&fake.slots["dialog"]).contains("Stream Volume"));
    fake.set_widget("dialog", "percent", "30", ADA);
    assert_eq!(sets(&fake).last().unwrap(), &json!({ "person": ADA, "stream": true, "percent": 30 }));
    assert_eq!(fake.storage["saved"], json!({ ADA: { "stream": 30 } }));
    fake.click("dialog", "reset", ADA);
    assert_eq!(sets(&fake).last().unwrap(), &json!({ "person": ADA, "stream": true, "percent": 54 }));
    assert_eq!(fake.storage["saved"], json!({}), "54 is a stream as it comes: nothing to keep");
    let dialog = words(&fake.slots["dialog"]);
    assert!(dialog.contains("Stream Volume") && dialog.contains("54 is as they come"), "the dialog stays for another number: {dialog}");
    fake.keep_drawings("better-volume");
    fake.assert_clean();
}

#[test]
fn outside_a_call_it_says_so() {
    let mut fake = Fake::new("better-volume").answer("voice.person_volume", |_| json!({ "error": "not in a call" })).start();
    fake.menu("user", ADA);
    assert!(!fake.slots.contains_key("dialog"));
    assert!(fake.toasts.iter().any(|t| t.contains("in your call")), "{:?}", fake.toasts);
}

#[test]
fn saved_numbers_are_set_again_once_per_call() {
    let mut fake = Fake::new("better-volume")
        .stored("saved", json!({ ADA: { "user": 180, "stream": 20 } }))
        .answer("voice.person_volume", levels(100, 54))
        .start();
    fake.event("voice_state", Some(ROOM), None, true, call(false));
    assert_eq!(sets(&fake), vec![json!({ "person": ADA, "stream": false, "percent": 180 })], "no stream, no stream volume");
    // Another change in the same call sets nothing again.
    fake.event("voice_state", Some(ROOM), None, true, call(false));
    assert_eq!(sets(&fake).len(), 1);
    // Their stream starts: its number is set.
    fake.event("voice_state", Some(ROOM), None, true, call(true));
    assert_eq!(sets(&fake).last().unwrap(), &json!({ "person": ADA, "stream": true, "percent": 20 }));
    // The call ends and a new one begins: set again.
    fake.event("voice_state", None, None, true, json!({ "room": null, "people": [] }));
    fake.event("voice_state", Some(ROOM), None, true, call(false));
    assert_eq!(sets(&fake).len(), 3);
    fake.assert_clean();
}

#[test]
fn the_setting_turns_setting_again_off() {
    let mut fake = Fake::new("better-volume").stored("saved", json!({ ADA: { "user": 180 } })).setting("reapply", json!(false)).answer("voice.person_volume", levels(100, 54)).start();
    fake.event("voice_state", Some(ROOM), None, true, call(false));
    assert!(sets(&fake).is_empty());
    fake.change(json!({ "reapply": true }));
    fake.event("voice_state", Some(ROOM), None, true, call(false));
    assert_eq!(sets(&fake).len(), 1);
    fake.assert_clean();
}

#[test]
fn a_slider_moved_since_wins_over_the_saved_number() {
    // Yapfast reports 130 for the voice (the slider was moved) and the stream at its 54 default.
    let mut fake = Fake::new("better-volume")
        .stored("saved", json!({ ADA: { "user": 180, "stream": 20 } }))
        .answer("voice.person_volume", levels(130, 54))
        .start();
    fake.event("voice_state", Some(ROOM), None, true, call(true));
    assert_eq!(sets(&fake), vec![json!({ "person": ADA, "stream": true, "percent": 20 })], "only the stream, still at its default");
    assert_eq!(fake.storage["saved"], json!({ ADA: { "stream": 20 } }), "the voice number is forgotten");
    fake.assert_clean();
}

#[test]
fn a_saved_number_the_host_still_has_is_not_a_slider_move() {
    let mut fake = Fake::new("better-volume").stored("saved", json!({ ADA: { "user": 180 } })).answer("voice.person_volume", levels(180, 54)).start();
    fake.event("voice_state", Some(ROOM), None, true, call(false));
    assert_eq!(fake.storage["saved"], json!({ ADA: { "user": 180 } }));
}
