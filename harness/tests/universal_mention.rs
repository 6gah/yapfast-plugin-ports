//! Universal Mention in the helper: people are remembered, found and mentioned.
use ports_harness::Fake;
use serde_json::json;

fn said(fake: &mut Fake, id: &str, name: &str) {
    fake.event("message_create", Some("discord:1:2"), Some(id), false, json!({
        "id": "m1", "room": "discord:1:2", "body": "hi", "at": 1,
        "author": { "id": id, "name": name.to_lowercase(), "display_name": name }
    }));
}

#[test]
fn a_seen_person_is_mentioned_by_name() {
    let mut fake = Fake::new("universal-mention").setting("remember", json!(true)).start();
    said(&mut fake, "123456789012345678", "Ada");
    let outcome = fake.command("mention", json!({ "who": "ada" }));
    assert_eq!(outcome["notice"]["text"], "Mentioning Ada", "{outcome}");
    assert_eq!(fake.last("composer.insert")["text"], "<@123456789012345678> ");
    assert!(fake.command("mention", json!({ "who": "nobody" }))["failed"]["message"].as_str().unwrap().contains("nobody"));
    fake.assert_clean();
}

#[test]
fn a_typed_id_is_a_mention_when_sent() {
    let mut fake = Fake::new("universal-mention").setting("remember", json!(true)).start();
    assert_eq!(fake.send("discord:1:2", "hey @223456789012345678")["changed"]["draft"]["body"], "hey <@223456789012345678>");
    let mut off = Fake::new("universal-mention").setting("remember", json!(true)).setting("raw_ids", json!(false)).start();
    assert_eq!(off.send("discord:1:2", "hey @223456789012345678"), json!("unchanged"));
}

#[test]
fn many_matches_are_listed_not_guessed() {
    let mut fake = Fake::new("universal-mention").setting("remember", json!(true)).start();
    said(&mut fake, "123456789012345671", "Sam");
    said(&mut fake, "123456789012345672", "Samantha");
    let outcome = fake.command("mention", json!({ "who": "sam" }));
    assert!(outcome["notice"]["text"].as_str().unwrap().contains("More than one"), "{outcome}");
    assert!(fake.called_with("composer.insert").is_empty());
}
