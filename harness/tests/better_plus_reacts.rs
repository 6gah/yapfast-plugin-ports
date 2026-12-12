//! Better Plus Reacts in the helper: +emoji reacts and stops the message.
use ports_harness::{Fake, ok};
use serde_json::json;

fn message(id: &str, own: bool) -> serde_json::Value {
    json!({ "id": id, "room": "discord:1:2", "body": "x", "at": 1, "author": { "id": "9", "name": "a", "own": own } })
}

fn start() -> Fake {
    let mut fake = Fake::new("better-plus-reacts")
        .answer("messages.history", |_| ok(json!([message("d:1", false), message("d:2", true), message("d:3", false)])))
        .start();
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({ "id": "discord:1:2", "name": "general" }));
    fake
}

#[test]
fn plus_emoji_reacts_and_blocks_the_send() {
    let mut fake = start();
    let outcome = fake.send("discord:1:2", "+😀");
    fake.settle();
    fake.settle();
    assert!(outcome["block"]["reason"].is_string(), "{outcome}");
    let react = fake.last("messages.react");
    assert_eq!(react["message"], "d:3");
    assert_eq!(react["emoji"], "😀");
    assert!(fake.called_with("composer.set_draft").is_empty(), "a send is no gesture: the box is left alone");
    assert!(fake.toasts.iter().any(|toast| toast.contains("😀")), "{:?}", fake.toasts);
    let outcome = fake.send("discord:1:2", "+++<:cat:42>");
    fake.settle();
    assert!(outcome["block"].is_object());
    assert_eq!(fake.last("messages.react")["message"], "d:1");
    assert_eq!(fake.last("messages.react")["emoji"], "cat:42");
    fake.assert_clean();
    fake.keep_drawings("better-plus-reacts");
}

#[test]
fn new_messages_count_and_ordinary_text_goes_through() {
    let mut fake = start();
    fake.event("message_create", Some("discord:1:2"), Some("7"), false, message("d:4", false));
    fake.send("discord:1:2", "++😀");
    fake.settle();
    assert_eq!(fake.last("messages.react")["message"], "d:3");
    assert_eq!(fake.send("discord:1:2", "+1"), json!("unchanged"));
    assert_eq!(fake.send("discord:1:2", "hello +😀"), json!("unchanged"));
}

#[test]
fn own_messages_can_be_skipped_and_too_far_is_refused() {
    let mut fake = Fake::new("better-plus-reacts")
        .answer("messages.history", |_| ok(json!([message("d:1", false), message("d:2", true)])))
        .setting("own", json!(false))
        .start();
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({ "id": "discord:1:2", "name": "general" }));
    fake.send("discord:1:2", "+😀");
    fake.settle();
    assert_eq!(fake.last("messages.react")["message"], "d:1");
    fake.clear();
    let outcome = fake.send("discord:1:2", "++😀");
    fake.settle();
    assert!(outcome["block"].is_object());
    assert!(fake.called_with("messages.react").is_empty());
}
