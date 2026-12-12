//! Sed Enhanced in the helper: s/find/replace/ edits the last message it saw
//! of yours, deletes when nothing is left, and edits the one replied to.
use ports_harness::{Fake, ok};
use serde_json::json;

fn mine(id: &str, body: &str) -> serde_json::Value {
    // `at` follows the id (d:1 is older than d:2): the plugin sorts a history page by time.
    let at: u64 = id.trim_start_matches("d:").parse().unwrap_or(1);
    json!({ "id": id, "room": "discord:1:2", "body": body, "at": at, "author": { "id": "7", "name": "me", "own": true } })
}

#[test]
fn an_expression_edits_your_last_message() {
    let mut fake = Fake::new("sed-enhanced")
        .answer("messages.history", |_| ok(json!([mine("d:2", "teh cat"), mine("d:1", "older")])))
        .start();
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({ "id": "discord:1:2", "name": "general" }));
    let out = fake.send("discord:1:2", "s/teh/the/");
    assert_eq!(out["block"]["reason"], "Edited your message");
    assert_eq!(fake.last("messages.edit"), json!({ "room": "discord:1:2", "message": "d:2", "body": "the cat" }));
    assert_eq!(fake.send("discord:1:2", "just chatting"), json!("unchanged"));
    fake.event("message_create", Some("discord:1:2"), Some("7"), true, mine("d:3", "aaa"));
    fake.send("discord:1:2", "s/a/b/g");
    assert_eq!(fake.last("messages.edit")["body"], "bbb");
    let out = fake.send("discord:1:2", "s/bbb//");
    assert_eq!(out["block"]["reason"], "Deleted your message");
    assert_eq!(fake.last("messages.delete"), json!({ "room": "discord:1:2", "message": "d:3" }));
    let reply = fake.hook("message_pre_send", json!({ "draft": { "room": "discord:1:2", "body": "s/older/newer/", "reply_to": "d:1", "attachments": [] } }));
    assert_eq!(reply["block"]["reason"], "Edited your message");
    assert_eq!(fake.last("messages.edit")["message"], "d:1");
    let note = fake.command("sed", json!({ "expression": "s/cat/dog/" }));
    assert_eq!(note["notice"]["text"], "Edited your message");
    fake.assert_clean();
}
