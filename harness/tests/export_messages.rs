//! Export messages in the helper: the menu row and the command hand a file to the save dialog.
use ports_harness::{Fake, ok};
use serde_json::json;

fn message(id: &str, at: u64) -> serde_json::Value {
    json!({ "id": id, "room": "discord:1:2", "body": format!("body {id}"), "at": at,
            "author": { "id": "42", "name": "ada", "display_name": "Ada" } })
}

#[test]
fn a_message_and_a_conversation_are_saved() {
    let mut fake = Fake::new("export-messages")
        .answer("messages.get", |payload| ok(message(payload["message"].as_str().unwrap(), 1_767_225_600_000)))
        .answer("messages.history", |_| ok(json!([message("2", 1_767_225_660_000), message("1", 1_767_225_600_000)])))
        .start();
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({}));
    fake.menu("export", "d:5");
    let saved = fake.last("files.save");
    assert_eq!(saved["name"], "message-5-2026-01-01.txt");
    assert_eq!(saved["text"], "[2026-01-01 00:00:00] Ada: body d:5\n");
    fake.finish("files.save", ok(json!({ "saved": true, "name": "message-5-2026-01-01.txt" })));
    assert!(fake.toasts.iter().any(|t| t == "Message exported successfully as message-5-2026-01-01.txt"), "{:?}", fake.toasts);
    fake.keep_drawings("export-messages");
    fake.command("export-messages", json!({ "count": 2 }));
    assert_eq!(fake.last("messages.history")["limit"], 2);
    let all = fake.last("files.save");
    assert_eq!(all["name"], "messages.txt");
    assert!(all["text"].as_str().unwrap().find("body 1").unwrap() < all["text"].as_str().unwrap().find("body 2").unwrap(), "oldest first");
    fake.assert_clean();
}

#[test]
fn json_is_a_setting() {
    let mut fake = Fake::new("export-messages")
        .setting("format", json!("json"))
        .answer("messages.get", |payload| ok(message(payload["message"].as_str().unwrap(), 1_767_225_600_000)))
        .start();
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({}));
    fake.menu("export", "7");
    assert_eq!(fake.last("files.save")["name"], "message-7-2026-01-01.json");
}

#[test]
fn export_contacts_saves_the_friends_list() {
    let mut fake = Fake::new("export-messages")
        .answer("people.friends", |_| ok(json!([{ "id": "1", "name": "ada" }, { "id": "2", "name": "zed" }])))
        .answer("people.blocked", |_| ok(json!([{ "id": "3", "name": "troll" }])))
        .start();
    assert!(!fake.slots["settings.page"].to_string().contains("\"contacts\""), "only while Export Contacts is on");
    fake.change(json!({ "export_contacts": true }));
    fake.click("settings.page", "contacts", "");
    let saved = fake.finish("files.save", ok(json!({ "saved": true })));
    assert_eq!(saved["name"], "contacts.json");
    let list: serde_json::Value = serde_json::from_str(saved["text"].as_str().unwrap()).unwrap();
    assert_eq!(list["friendsAdded"], json!(["ada", "zed"]));
    assert_eq!(list["blockedUsers"], json!(["troll"]));
    assert!(fake.toasts.iter().any(|toast| toast == "Contacts exported successfully as contacts.json"), "{:?}", fake.toasts);
    fake.keep_drawings("export-messages-page");
    fake.assert_clean();
}
