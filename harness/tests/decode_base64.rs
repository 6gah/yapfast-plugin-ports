//! Decode Base64 in the helper: the button and the menu row decode what the
//! message holds, into a dialog or onto the clipboard.
use ports_harness::{Fake, ok, words};
use serde_json::json;

fn answer() -> serde_json::Value {
    ok(json!({ "id": "d:9", "room": "discord:1:2", "body": "see aGVsbG8gdGhlcmUsIGZyaWVuZA== ok", "at": 1, "author": { "id": "5", "name": "bo" } }))
}

#[test]
fn the_message_is_decoded() {
    let mut fake = Fake::new("decode-base64").answer("messages.get", |_| answer()).start();
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({}));
    fake.click("message.actions", "decode", "d:9");
    assert!(words(&fake.slots["dialog"]).contains("hello there, friend"));
    fake.click("dialog", "copy0", "");
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "hello there, friend" }));
    fake.change(json!({ "action": "copy" }));
    fake.menu("decode", "d:9");
    assert_eq!(fake.last("clipboard.write")["text"], "hello there, friend");
    fake.keep_drawings("decode-base64");
    fake.assert_clean();
}
