//! Hop On, function pass: live events (raw text, bare ids) become a toast and an open.url.
use ports_harness::{Fake, ok, real, real::Part::*, words};
use serde_json::json;

fn live(room: &str, parts: &[real::Part]) -> serde_json::Value {
    real::message(room, real::MESSAGE, real::ALICE, "Alice", parts)
}

#[test]
fn a_live_match_in_the_open_room_toasts_words_not_ids() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let other = real::room(real::GUILD, real::THREAD);
    let mut fake = Fake::new("hop-on").setting("url", json!("steam://run/1")).start();
    fake.event("room_selected", Some(&room), None, false, real::room_view(&room, "general"));
    let parts = [User { id: real::BOB, name: "Bob" }, Text(" hop on fn "), Emoji { name: "wave", id: real::EMOJI, animated: false }];
    fake.event("message_create", Some(&other), Some(real::ALICE), false, live(&other, &parts));
    assert!(!fake.slots.contains_key("toast"), "another room");
    fake.event("message_create", Some(&room), Some(real::ALICE), false, live(&room, &parts));
    let toast = words(&fake.slots["toast"]);
    assert!(toast.contains("Alice: @Bob hop on fn :wave:"), "{toast}");
    assert!(!toast.contains("<@") && !toast.contains(real::BOB) && !toast.contains(real::EMOJI), "raw ids in the toast: {toast}");
    assert!(fake.slots["toast"].to_string().contains("Opens Steam"));
    fake.click("toast", "hop", &room);
    assert_eq!(fake.last("open.url"), json!({ "url": "steam://run/1" }));
}

#[test]
fn the_open_room_is_found_when_started_after_it_was_opened() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let selected = room.clone();
    let mut fake = Fake::new("hop-on")
        .answer("rooms.selected", move |_| ok(real::room_view(&selected, "general")))
        .start();
    // No room_selected event ever reaches it: the account opened the room before the plugin started.
    fake.event("message_create", Some(&room), Some(real::ALICE), false, live(&room, &[Text("hop on fn")]));
    assert!(fake.slots.contains_key("toast"), "calls: {:?}", fake.methods());
}

#[test]
fn own_messages_and_the_pattern_setting() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let mut fake = Fake::new("hop-on").setting("own", json!(false)).start();
    fake.event("room_selected", Some(&room), None, false, real::room_view(&room, "general"));
    fake.event("message_create", Some(&room), Some(real::ME), true, live(&room, &[Text("hop on fn")]));
    assert!(!fake.slots.contains_key("toast"), "own off");
    fake.change(json!({ "own": true }));
    fake.event("message_create", Some(&room), Some(real::ME), true, live(&room, &[Text("hop on fn")]));
    assert!(fake.slots.contains_key("toast"), "own on");
    fake.change(json!({ "regex": "^pizza$" }));
    fake.click("toast", "hop", &room);
    fake.event("message_create", Some(&room), Some(real::ALICE), false, live(&room, &[Text("hop on fn")]));
    assert!(!fake.slots.contains_key("toast"), "regex changed");
}
