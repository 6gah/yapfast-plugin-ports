//! Quick Mention in the helper: its hover bar button inserts the author's
//! mention, from a message it saw or one it asks the timeline for.
use ports_harness::{Fake, ok, words};
use serde_json::json;

fn message(id: &str, author: &str) -> serde_json::Value {
    json!({ "id": id, "room": "discord:1:2", "body": "hey", "at": 1,
            "author": { "id": author, "name": "ada", "display_name": "Ada" } })
}

#[test]
fn the_button_inserts_a_mention() {
    let mut fake = Fake::new("quick-mention")
        .answer("messages.get", |payload| ok(message(payload["message"].as_str().unwrap(), "discord:120616645741563977")))
        .answer("messages.history", |_| ok(json!([message("d:5", "discord:120616645741563955")])))
        .start();
    assert!(fake.slots["message.actions"].to_string().contains(r#""icon":"at""#), "{}", fake.slots["message.actions"]);
    assert!(words(&fake.slots["message.actions"]).contains("Quick Mention"));
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({}));
    fake.click("message.actions", "mention", "e:d:5");
    assert_eq!(fake.last("composer.insert"), json!({ "room": "discord:1:2", "text": "<@120616645741563955> " }));
    fake.click("message.actions", "mention", "e:d:9");
    assert_eq!(fake.last("messages.get")["message"], "d:9");
    assert_eq!(fake.last("composer.insert")["text"], "<@120616645741563977> ");
    for text in fake.called_with("composer.insert") {
        assert!(!text["text"].as_str().unwrap().contains("discord:"), "an internal id reached the composer: {text}");
    }
    fake.keep_drawings("quick-mention");
    fake.assert_clean();
}

#[test]
fn names_replies_and_the_menu_row() {
    let mut fake = Fake::new("quick-mention")
        .setting("format", json!("name"))
        .setting("reply", json!(true))
        .answer("messages.history", |_| ok(json!([message("d:5", "discord:120616645741563955")])))
        .start();
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({}));
    fake.menu("mention", "d:5");
    assert_eq!(fake.last("composer.insert")["text"], "@Ada ");
    assert_eq!(fake.last("discord.start_reply"), json!({ "room": "discord:1:2", "message": "d:5" }));
}
