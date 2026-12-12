//! Preview Message, function pass: the command / keybind / button read the draft of the open
//! room (`composer.get_draft {room}`) and show it; the room is found even when the plugin never
//! heard `room_selected`.
use ports_harness::{Fake, ok, real, words};
use serde_json::json;

fn room() -> String {
    real::room(real::GUILD, real::CHANNEL)
}

#[test]
fn the_command_and_keybind_read_the_open_rooms_draft() {
    let mut fake = Fake::new("preview-message").answer("composer.get_draft", |_| ok(json!("hey @Bob :wave:"))).start();
    fake.event("room_selected", Some(&room()), None, false, real::room_view(&room(), "general"));
    fake.command("preview", json!({}));
    assert_eq!(fake.last("composer.get_draft"), json!({ "room": room() }));
    let dialog = words(&fake.slots["dialog"]);
    assert!(dialog.contains("hey @Bob :wave:") && dialog.contains("15 characters"), "{dialog}");
    fake.clear();
    fake.input(json!({ "kind": "keybind", "action": "preview" }));
    assert_eq!(fake.last("composer.get_draft"), json!({ "room": room() }));
}

#[test]
fn works_when_started_after_the_room_was_opened() {
    let selected = room();
    let mut fake = Fake::new("preview-message")
        .answer("composer.get_draft", |_| ok(json!("draft text")))
        .answer("rooms.selected", move |_| ok(real::room_view(&selected, "general")))
        .start();
    fake.command("preview", json!({}));
    assert_eq!(fake.last("composer.get_draft"), json!({ "room": room() }), "no room_selected was ever sent");
}

#[test]
fn settings_change_the_preview() {
    let mut fake = Fake::new("preview-message").answer("composer.get_draft", |_| ok(json!("x".repeat(2500)))).start();
    fake.click("composer", "preview", &room());
    let dialog = words(&fake.slots["dialog"]);
    assert!(dialog.contains("2 messages at 2000 each"), "{dialog}");
    fake.change(json!({ "limit": 4000, "counts": false, "where": "banner" }));
    fake.click("composer", "preview", &room());
    let banner = words(&fake.slots["banner"]);
    assert!(!banner.contains("characters"), "{banner}");
}
