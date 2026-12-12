//! Hop On in the helper: a matching message in the open room offers a button,
//! and the button opens the address.
use ports_harness::{Fake, words};
use serde_json::json;

fn message(body: &str) -> serde_json::Value {
    json!({ "id": "d:9", "room": "discord:1:2", "body": body, "at": 1, "author": { "id": "7", "name": "ada", "display_name": "Ada" } })
}

#[test]
fn a_match_offers_the_link() {
    let mut fake = Fake::new("hop-on").setting("url", json!("https://example.test/play")).start();
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({ "id": "discord:1:2", "name": "general" }));
    fake.event("message_create", Some("discord:1:3"), Some("7"), false, message("hop on fn"));
    assert!(!fake.slots.contains_key("toast"), "another room");
    fake.event("message_create", Some("discord:1:2"), Some("7"), false, message("nothing"));
    assert!(!fake.slots.contains_key("toast"));
    fake.event("message_create", Some("discord:1:2"), Some("7"), false, message("Hop on FN"));
    let toast = words(&fake.slots["toast"]);
    assert!(toast.contains("Ada: Hop on FN") && toast.contains("Open"), "{toast}");
    assert!(fake.slots["toast"].to_string().contains("Opens example.test"), "what the button opens");
    fake.keep_drawings("hop-on");
    fake.click("toast", "hop", "discord:1:2");
    assert_eq!(fake.last("open.url"), json!({ "url": "https://example.test/play" }));
    assert!(!fake.slots.contains_key("toast"), "the toast goes once used");
    fake.assert_clean();
}

#[test]
fn a_blocked_person_is_skipped_as_in_the_original() {
    let mut fake = Fake::new("hop-on")
        .setting("url", json!("https://example.test/play"))
        .answer("people.blocked", |_| ports_harness::ok(json!([{ "id": "discord:7", "name": "ada" }])))
        .start();
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({ "id": "discord:1:2", "name": "general" }));
    fake.event("message_create", Some("discord:1:2"), Some("7"), false, message("Hop on FN"));
    assert!(!fake.slots.contains_key("toast"), "someone blocked offers nothing");
    fake.assert_clean();
}
