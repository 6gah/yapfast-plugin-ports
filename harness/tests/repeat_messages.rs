//! Repeat Messages in the helper: the menu rows send the text again, or reply.
use ports_harness::{Fake, denied, ok};
use serde_json::json;

fn message() -> serde_json::Value {
    json!({ "id": "d:55", "room": "discord:1:2", "body": "hello there", "at": 1,
        "author": { "id": "9", "name": "ada" },
        "attachments": [{ "id": "3", "name": "cat.png", "bytes": 1, "media": "discord://x" }] })
}

fn start() -> Fake {
    let mut fake = Fake::new("repeat-messages").answer("messages.get", |_| ok(message())).start();
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({ "id": "discord:1:2", "name": "general" }));
    fake
}

#[test]
fn repeat_sends_the_same_text() {
    let mut fake = start();
    fake.menu("repeat", "d:55");
    assert_eq!(fake.last("messages.get")["room"], "discord:1:2");
    assert_eq!(fake.last("messages.send")["body"], "hello there\nAttachments:\n - cat.png");
    fake.assert_clean();
}

#[test]
fn reply_sets_the_reply_and_leaves_the_text_in_the_box() {
    let mut fake = start();
    fake.menu("reply", "d:55");
    assert_eq!(fake.last("discord.start_reply")["message"], "d:55");
    assert!(fake.last("composer.insert")["text"].as_str().unwrap().starts_with("hello there"));
    assert!(fake.called_with("messages.send").is_empty());
}

#[test]
fn attachments_can_be_left_out_and_a_gone_message_says_so() {
    let mut fake = Fake::new("repeat-messages")
        .answer("messages.get", |_| ok(message()))
        .setting("attachments", json!(false))
        .start();
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({ "id": "discord:1:2", "name": "general" }));
    fake.menu("repeat", "d:55");
    assert_eq!(fake.last("messages.send")["body"], "hello there");

    let mut gone = Fake::new("repeat-messages").answer("messages.get", |_| denied("no such message")).start();
    gone.event("room_selected", Some("discord:1:2"), None, true, json!({ "id": "discord:1:2", "name": "general" }));
    gone.menu("repeat", "d:404");
    assert!(gone.called_with("messages.send").is_empty());
    assert!(gone.toasts.iter().any(|toast| toast.contains("no such message")), "the host's own reason: {:?}", gone.toasts);
    gone.keep_drawings("repeat-messages");

    let mut missing = Fake::new("repeat-messages").answer("messages.get", |_| ok(json!(null))).start();
    missing.event("room_selected", Some("discord:1:2"), None, true, json!({ "id": "discord:1:2", "name": "general" }));
    missing.menu("repeat", "d:405");
    assert!(missing.toasts.iter().any(|toast| toast.contains("isn't available")), "{:?}", missing.toasts);
}
