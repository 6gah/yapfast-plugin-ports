//! Decode Base64 with the real shapes: the hover button's subject and the menu target are
//! `d:<snowflake>`, `messages.get` of the open room answers the TIMELINE view (rendered body),
//! and the room may never have been announced to the plugin.
use ports_harness::{Fake, ok, real::{self, Part::*}, words};
use serde_json::json;

fn room() -> String {
    real::room(real::GUILD, real::CHANNEL)
}

fn message() -> serde_json::Value {
    ok(real::timeline_message(&room(), &real::message_id(real::MESSAGE), real::ALICE, "Alice",
        &[Text("hey "), User { id: real::BOB, name: "Bob" }, Text(" aGVsbG8gdGhlcmUsIGZyaWVuZA== and "), Emoji { name: "wave", id: real::EMOJI, animated: false }]))
}

#[test]
fn the_hover_button_and_the_menu_row_decode_the_open_message_even_without_room_selected() {
    let mut fake = Fake::new("decode-base64").answer("messages.get", |_| message()).answer("rooms.selected", |_| ok(real::room_view(&real::room(real::GUILD, real::CHANNEL), "general"))).start();
    fake.click("message.actions", "decode", &real::menu_message(real::MESSAGE));
    assert_eq!(fake.last("messages.get"), json!({ "room": room(), "message": "d:1400000000000000001" }));
    assert!(words(&fake.slots["dialog"]).contains("hello there, friend"));
    fake.change(json!({ "action": "copy" }));
    fake.menu("decode", &real::menu_message(real::MESSAGE));
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "hello there, friend" }));
}

#[test]
fn only_readable_pieces_and_the_length_setting_decide() {
    let mut fake = Fake::new("decode-base64").setting("action", json!("copy")).answer("messages.get", |_| message()).answer("rooms.selected", |_| ok(real::room_view(&real::room(real::GUILD, real::CHANNEL), "general"))).start();
    fake.change(json!({ "min_length": 40 }));
    fake.toasts.clear();
    fake.menu("decode", "d:1400000000000000001");
    assert!(fake.toasts.iter().any(|t| t.starts_with("No Base64")), "{:?}", fake.toasts);
    // A snowflake in the body is digits, which are valid base64 but not text: never offered.
    let mut fake = Fake::new("decode-base64").setting("action", json!("copy")).setting("min_length", json!(8))
        .answer("messages.get", |_| ok(real::timeline_message(&real::room(real::GUILD, real::CHANNEL), "d:1", real::ALICE, "Alice", &[Text("ids 1206166457415639042 1300000000000000001")])))
        .answer("rooms.selected", |_| ok(real::room_view(&real::room(real::GUILD, real::CHANNEL), "general")))
        .start();
    fake.menu("decode", "d:1");
    assert!(fake.called_with("clipboard.write").is_empty(), "{:?}", fake.called_with("clipboard.write"));
}

#[test]
fn the_button_setting_shows_or_hides_the_hover_row() {
    let mut fake = Fake::new("decode-base64").start();
    assert!(fake.slots.contains_key("message.actions"));
    fake.change(json!({ "button": false }));
    assert!(!fake.slots.contains_key("message.actions") || fake.slots["message.actions"].is_null());
}
