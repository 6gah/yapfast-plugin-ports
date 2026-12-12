//! Custom Commands in the helper: tags from settings and from /tag-add are
//! sent, filled, listed, kept private, and expanded inline.
use ports_harness::Fake;
use serde_json::json;

#[test]
fn tags_send_fill_and_list() {
    let mut fake = Fake::new("custom-commands")
        .setting("tags", json!([{ "name": "hi", "text": "Hello {{who=everyone}}!", "private": false }]))
        .setting("inline", json!(";;"))
        .start();
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({}));
    assert_eq!(fake.command("tag", json!({ "name": "hi", "args": "who=Ada" })), json!("none"));
    assert_eq!(fake.last("messages.send"), json!({ "room": "discord:1:2", "body": "Hello Ada!" }));
    let private = fake.command("tag", json!({ "name": "hi", "private": true }));
    assert_eq!(private["notice"]["text"], "Hello everyone!");
    fake.command("tag-add", json!({ "name": "brb", "text": "be right back" }));
    assert!(fake.storage["made"]["brb"].is_array());
    assert!(fake.command("tags", json!({}))["notice"]["text"].as_str().unwrap().contains("`brb`"));
    assert_eq!(fake.send("discord:1:2", "ok ;;brb")["changed"]["draft"]["body"], "ok be right back");
    assert!(fake.command("tag", json!({ "name": "nope" }))["failed"]["message"].is_string());
    fake.command("tag-delete", json!({ "name": "brb" }));
    assert_eq!(fake.send("discord:1:2", "ok ;;brb"), json!("unchanged"));
    fake.assert_clean();
}
