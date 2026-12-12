//! At Someone in the helper: @someone becomes a mention of someone who spoke.
use ports_harness::{Fake, ok};
use serde_json::json;

fn message(id: &str, author: &str, bot: bool, own: bool) -> serde_json::Value {
    json!({ "id": id, "room": "discord:1:2", "body": "hi", "at": 1,
            "author": { "id": author, "name": "n", "bot": bot, "own": own } })
}

#[test]
fn someone_is_picked_from_who_spoke() {
    let mut fake = Fake::new("at-someone")
        .answer("messages.history", |_| ok(json!([message("1", "111111111111111111", false, false), message("2", "999", true, false), message("3", "888", false, true)])))
        .start();
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({}));
    let out = fake.send("discord:1:2", "hello @someone, and @someonelse");
    assert_eq!(out["changed"]["draft"]["body"], "hello <@111111111111111111>, and @someonelse", "{out}");
    assert_eq!(fake.send("discord:1:2", "no trigger"), json!("unchanged"));
    assert_eq!(fake.send("discord:1:99", "@someone"), json!("unchanged"), "nobody known there");
    fake.event("message_create", Some("discord:1:99"), Some("5"), false, { let mut m = message("4", "5", false, false); m["room"] = json!("discord:1:99"); m });
    assert_eq!(fake.send("discord:1:99", "@someone")["changed"]["draft"]["body"], "<@5>");
    fake.assert_clean();
}
