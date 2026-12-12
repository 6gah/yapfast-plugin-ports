//! Message Burst in the helper: a quick follow-up becomes an edit of your last message.
use ports_harness::{Fake, denied, pending};
use serde_json::json;

fn message(id: &str, body: &str, own: bool, at: u64) -> serde_json::Value {
    json!({ "id": id, "room": "discord:1:2", "body": body, "at": at,
            "author": { "id": "7", "name": "me", "own": own } })
}

fn with_file(id: &str, at: u64) -> serde_json::Value {
    let mut m = message(id, "look", true, at);
    m["attachments"] = json!([{ "id": "a1", "name": "cat.png", "bytes": 1200, "media": "discord://a1" }]);
    m
}

const NOW: u64 = 1_767_225_600_000;

#[test]
fn a_follow_up_is_merged() {
    let mut fake = Fake::new("message-burst").start();
    assert_eq!(fake.send("discord:1:2", "first"), json!("unchanged"), "nothing before it");
    fake.event("message_create", Some("discord:1:2"), Some("7"), true, message("m1", "first", true, NOW - 1_000));
    let out = fake.send("discord:1:2", "second");
    assert!(out["block"]["reason"].is_string(), "{out}");
    assert_eq!(fake.last("messages.edit"), json!({ "room": "discord:1:2", "message": "m1", "body": "first\nsecond" }));
    let again = fake.send("discord:1:2", "third");
    assert!(again["block"].is_object(), "{again} {:?}", fake.logs);
    assert_eq!(fake.last("messages.edit")["body"], "first\nsecond\nthird");
    fake.assert_clean();
}

#[test]
fn someone_else_speaking_or_time_passing_stops_it() {
    let mut fake = Fake::new("message-burst").start();
    fake.event("message_create", Some("discord:1:2"), Some("7"), true, message("m1", "first", true, NOW - 5_000));
    fake.event("message_create", Some("discord:1:2"), Some("8"), false, message("m2", "hello", false, NOW - 4_000));
    assert_eq!(fake.send("discord:1:2", "second"), json!("unchanged"));
    fake.event("message_create", Some("discord:1:2"), Some("7"), true, message("m3", "mine", true, NOW - 120_000));
    assert_eq!(fake.send("discord:1:2", "late"), json!("unchanged"), "outside the window");
    assert!(fake.called_with("messages.edit").is_empty());
}

#[test]
fn a_refused_edit_lets_the_message_go_and_a_late_failure_sends_it() {
    let mut fake = Fake::new("message-burst").answer("messages.edit", |_| denied("five in ten seconds")).start();
    fake.event("message_create", Some("discord:1:2"), Some("7"), true, message("m1", "first", true, NOW - 1_000));
    assert_eq!(fake.send("discord:1:2", "second"), json!("unchanged"), "refused at once: sent as it is");

    let mut fake = Fake::new("message-burst").answer("messages.edit", |_| pending("e")).start();
    fake.event("message_create", Some("discord:1:2"), Some("7"), true, message("m1", "first", true, NOW - 1_000));
    assert!(fake.send("discord:1:2", "second")["block"].is_object());
    fake.finish("messages.edit", denied("the message is gone"));
    fake.settle();
    assert_eq!(fake.last("messages.send"), json!({ "room": "discord:1:2", "body": "second" }));
    assert!(fake.toasts.iter().any(|t| t.contains("on its own")));
}

#[test]
fn a_message_with_a_file_is_left_alone_unless_asked() {
    let mut fake = Fake::new("message-burst").start();
    fake.event("message_create", Some("discord:1:2"), Some("7"), true, with_file("m1", NOW - 1_000));
    assert_eq!(fake.send("discord:1:2", "second"), json!("unchanged"));
    let mut fake = Fake::new("message-burst").setting("attachments", json!(true)).setting("toast", json!(true)).start();
    fake.event("message_create", Some("discord:1:2"), Some("7"), true, with_file("m1", NOW - 1_000));
    assert!(fake.send("discord:1:2", "second")["block"].is_object());
    fake.keep_drawings("message-burst");
    fake.assert_clean();
}

#[test]
fn the_settings_page_is_in_sections() {
    let fake = ports_harness::Fake::new("message-burst").start();
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("settings_form") && page.contains("\"Merging\""), "{page}");
    fake.keep_drawings("message-burst-settings");
}
