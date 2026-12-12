//! Auto Jump To Message in the helper: a mention while Yapfast is away puts
//! up an offer that names its conversation, and nothing else does; a click on
//! the offer shows the message.
use ports_harness::{Fake, ok};
use serde_json::json;

fn said(id: &str, room: &str, body: &str, mentions_me: bool) -> serde_json::Value {
    json!({ "id": id, "room": room, "body": body, "at": 1_767_225_600_000u64, "mentions_me": mentions_me,
            "author": { "id": "42", "name": "ada", "display_name": "Ada" } })
}

#[test]
fn a_mention_in_front_is_a_toast_and_away_is_yapfasts_own() {
    let mut fake = Fake::new("auto-jump-to-message")
        .answer("rooms.get", |payload| ok(json!({ "id": payload["room"], "name": "general", "network": "discord", "server": "1" })))
        .start();
    assert_eq!(fake.last("timers.every")["tag"], "mutes");
    fake.event("message_create", Some("discord:1:2"), Some("42"), false, said("d:1", "discord:1:2", "hi @you", true));
    let toast = fake.last("ui.toast");
    assert_eq!(toast["room"], "discord:1:2");
    assert_eq!(toast["text"], "Ada in #general: hi @you");
    assert!(toast["id"].as_str().unwrap().starts_with("jump-"));
    // Away, Yapfast's own desktop notification tells the person: nothing from here.
    fake.event("app_focus", None, None, false, json!({ "focused": false }));
    fake.event("message_create", Some("discord:1:5"), Some("42"), false, said("d:2", "discord:1:5", "hi @you", true));
    assert_eq!(fake.called_with("ui.toast").len(), 1, "away: Yapfast's own notification");
    assert!(fake.called_with("notify.send").is_empty(), "this port sends no system notification");
    fake.change(json!({ "when_away": true }));
    fake.event("message_create", Some("discord:1:5"), Some("42"), false, said("d:2b", "discord:1:5", "hi @you", true));
    assert_eq!(fake.called_with("ui.toast").len(), 2, "asked for, away offers too");
    fake.change(json!({ "when_away": false }));
    fake.event("app_focus", None, None, false, json!({ "focused": true }));
    fake.event("message_create", Some("discord:1:2"), Some("42"), false, said("d:3", "discord:1:2", "again", true));
    assert_eq!(fake.called_with("ui.toast").len(), 2, "the conversation waits a moment");
    fake.event("message_create", Some("discord:1:4"), Some("42"), false, said("d:4", "discord:1:4", "no ping", false));
    assert_eq!(fake.called_with("ui.toast").len(), 2, "not a mention");
    fake.event("room_selected", Some("discord:1:7"), None, true, json!({}));
    fake.event("message_create", Some("discord:1:7"), Some("42"), false, said("d:6", "discord:1:7", "here", true));
    assert_eq!(fake.called_with("ui.toast").len(), 2, "already open");
    fake.change(json!({ "preview": false }));
    fake.event("message_create", Some("discord:@me:9"), Some("42"), false, said("d:5", "discord:@me:9", "secret", false));
    let toast = fake.last("ui.toast");
    assert_eq!(toast, json!({ "text": "New message from Ada.", "room": "discord:@me:9", "id": toast["id"], "icon": "message" }));
    let first = fake.called_with("ui.toast")[0]["id"].as_str().unwrap().to_owned();
    fake.input(json!({ "kind": "clicked", "from": "toast", "id": first }));
    assert_eq!(fake.last("messages.jump_to"), json!({ "room": "discord:1:2", "message": "d:1" }));
    fake.change(json!({ "jump": false }));
    fake.input(json!({ "kind": "clicked", "from": "toast", "id": toast["id"] }));
    assert_eq!(fake.called_with("messages.jump_to").len(), 1, "without Show the message itself, only the conversation opens");
    fake.keep_drawings("auto-jump-to-message");
    fake.assert_clean();
}
