//! More Quick Reactions, function pass: the hover-bar / menu button reacts with the message
//! item and the emoji in a form `messages.react` takes (with `add: true`), in the open room,
//! also when the plugin started after it was opened.
use ports_harness::{Fake, ok, real};
use serde_json::json;

fn room() -> String {
    real::room(real::GUILD, real::CHANNEL)
}

#[test]
fn a_button_reacts_to_the_message_in_the_open_room() {
    let mut fake = Fake::new("more-quick-reactions").setting("emojis", json!(format!("👍 ❤️ wave:{} <:party:{}> <a:dance:{}>", real::EMOJI, real::EMOJI, real::EMOJI))).start();
    fake.event("room_selected", Some(&room()), None, false, real::room_view(&room(), "general"));
    fake.click("message.actions", "r0", &real::menu_message(real::MESSAGE));
    assert_eq!(fake.last("messages.react"), json!({ "room": room(), "message": "d:1400000000000000001", "emoji": "👍", "add": true }));
    fake.click("menu.message", "r2", &real::menu_message(real::MESSAGE));
    assert_eq!(fake.last("messages.react")["emoji"], format!("wave:{}", real::EMOJI));
    fake.click("menu.message", "r3", &real::menu_message(real::MESSAGE));
    assert_eq!(fake.last("messages.react")["emoji"], format!("<:party:{}>", real::EMOJI), "a pasted <:name:id> goes as it is: the host takes it");
    fake.click("menu.message", "r4", &real::menu_message(real::MESSAGE));
    assert_eq!(fake.last("messages.react")["emoji"], format!("<a:dance:{}>", real::EMOJI));
}

#[test]
fn works_when_started_after_the_room_was_opened() {
    let selected = room();
    let mut fake = Fake::new("more-quick-reactions").answer("rooms.selected", move |_| ok(real::room_view(&selected, "general"))).start();
    fake.click("message.actions", "r1", &real::menu_message(real::MESSAGE));
    assert_eq!(fake.last("messages.react"), json!({ "room": room(), "message": "d:1400000000000000001", "emoji": "❤️", "add": true }));
}

#[test]
fn settings_change_what_is_offered() {
    let mut fake = Fake::new("more-quick-reactions").start();
    fake.event("room_selected", Some(&room()), None, false, real::room_view(&room(), "general"));
    fake.change(json!({ "emojis": "🎉 🥳", "reaction_count": 2 }));
    fake.click("message.actions", "r0", &real::menu_message(real::MESSAGE));
    assert_eq!(fake.last("messages.react")["emoji"], "🎉");
    fake.clear();
    fake.click("menu.message", "r2", &real::menu_message(real::MESSAGE));
    assert!(fake.called_with("messages.react").is_empty(), "only two reactions are listed");
}
