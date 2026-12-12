//! ViewRaw in the helper: each menu row reads its subject and shows its raw
//! data in a dialog; the buttons copy.
use ports_harness::{Fake, ok, words};
use serde_json::json;

const ROOM: &str = "discord:111111111111111111:222222222222222222";

fn message() -> serde_json::Value {
    ok(json!({ "id": "d:9", "room": ROOM, "body": "hi @Ann", "body_raw": "hi <@5>", "at": 1,
               "author": { "id": "5", "name": "ann", "email": "ann@example.test" }, "deleted": true }))
}

#[test]
fn a_message_shows_and_copies() {
    let mut fake = Fake::new("view-raw").answer("messages.get", |_| message()).start();
    let button = fake.slots["message.actions"].to_string();
    assert!(button.contains("View raw"), "{button}");
    assert!(fake.slots["settings.page"].to_string().contains("Remove sensitive data") || fake.slots["settings.page"].to_string().contains("strip_sensitive_data"));
    fake.event("room_selected", Some(ROOM), None, true, json!({}));
    fake.menu("message", "d:9");
    assert_eq!(fake.last("messages.get"), json!({ "room": ROOM, "message": "d:9" }));
    let shown = fake.slots["dialog"].to_string();
    assert!(shown.contains("Raw Message Data") && shown.contains("Message Content") && shown.contains("hi <@5>") && shown.contains("Copy Message Data"), "{shown}");
    assert!(!shown.contains("ann@example.test") && !shown.contains("deleted"), "sensitive data and logger fields are stripped: {shown}");
    // Keys are alphabetical.
    assert!(shown.find("author").unwrap() < shown.find("body").unwrap());
    fake.keep_drawings("view-raw");
    fake.click("dialog", "copy_data", "");
    let copied = fake.last("clipboard.write")["text"].as_str().unwrap().to_owned();
    assert!(copied.contains("\"body_raw\": \"hi <@5>\"") && !copied.contains("email"), "{copied}");
    // Discord's ids: bare snowflakes, the room as channel_id and guild_id.
    assert!(copied.contains("\"id\": \"9\"") && copied.contains("\"channel_id\": \"222222222222222222\"") && copied.contains("\"guild_id\": \"111111111111111111\""), "{copied}");
    assert!(!copied.contains("discord:") && !copied.contains("d:9"), "{copied}");
    fake.click("dialog", "copy_content", "");
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "hi <@5>" }));
    // The menu's second row copies the content at once.
    fake.menu("message_copy", "d:9");
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "hi <@5>" }));
    fake.assert_clean();
}

#[test]
fn settings_change_behaviour() {
    let mut fake = Fake::new("view-raw").answer("messages.get", |_| message()).start();
    fake.event("room_selected", Some(ROOM), None, true, json!({}));
    fake.change(json!({ "strip_sensitive_data": false }));
    fake.menu("message", "d:9");
    assert!(fake.slots["dialog"].to_string().contains("ann@example.test"));
    // The toolbar button follows its setting.
    fake.change(json!({ "click_method": "copy" }));
    assert!(fake.slots["message.actions"].to_string().contains("Copy raw content"));
    fake.click("message.actions", "raw", "d:9");
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "hi <@5>" }));
    assert!(fake.toasts.iter().any(|t| t.contains("Content copied")), "{:?}", fake.toasts);
    fake.change(json!({ "hover_button": false }));
    assert!(!fake.slots.contains_key("message.actions"));
    fake.change(json!({ "hover_button": true, "click_method": "view" }));
    fake.click("message.actions", "raw", "d:9");
    assert!(fake.slots["dialog"].to_string().contains("Raw Message Data"));
    fake.assert_clean();
}

#[test]
fn an_empty_message_and_a_failed_read_are_quiet() {
    let mut fake = Fake::new("view-raw")
        .answer("messages.get", |_| ok(json!({ "id": "d:9", "body": "", "author": { "id": "5" } })))
        .answer("people.get", |_| ports_harness::denied("no"))
        .start();
    fake.menu("message_copy", "d:9");
    assert!(fake.called_with("clipboard.write").is_empty());
    assert!(fake.toasts.iter().any(|t| t == "Can't copy empty message."), "{:?}", fake.toasts);
    fake.menu("user", "5");
    assert!(fake.toasts.iter().any(|t| t.contains("Couldn't read")), "{:?}", fake.toasts);
    fake.assert_clean();
}

#[test]
fn people_conversations_servers_and_roles() {
    let mut fake = Fake::new("view-raw")
        .answer("people.get", |_| ok(json!({ "id": "5", "name": "ann", "phone": "1", "display_name": "Ann" })))
        .answer("people.profile", |_| ok(json!({ "id": "5", "name": "ann", "bio": "hello", "role_names": ["Mod"] })))
        .answer("rooms.get", |_| ok(json!({ "id": "x", "name": "general", "network": "discord" })))
        .answer("servers.list", |_| ok(json!([{ "id": "111111111111111111", "name": "Den", "muted": false }, { "id": "3", "name": "Other" }])))
        .answer("servers.details", |_| ok(json!({ "roles": [{ "id": "7", "name": "Mod", "position": 2 }], "emojis": [{ "id": "8", "name": "ok" }], "stickers": [] })))
        .start();
    fake.event("room_selected", Some(ROOM), None, true, json!({}));
    fake.menu("user", "5");
    let shown = fake.slots["dialog"].to_string();
    assert!(shown.contains("Raw User Data") && shown.contains("Ann") && !shown.contains("phone"), "{shown}");
    fake.menu("profile", "5");
    assert_eq!(fake.last("people.profile"), json!({ "person": "5", "server": "111111111111111111" }));
    assert!(fake.slots["dialog"].to_string().contains("Raw Profile Data") && fake.slots["dialog"].to_string().contains("hello"));
    fake.menu("channel", ROOM);
    assert!(fake.slots["dialog"].to_string().contains("Raw Channel Data") && fake.slots["dialog"].to_string().contains("general"));
    fake.menu("server", "111111111111111111");
    let shown = fake.slots["dialog"].to_string();
    assert!(shown.contains("Raw Server Data") && shown.contains("Den") && shown.contains("emojis") && shown.contains("Mod"), "{shown}");
    fake.menu("role", "111111111111111111:7");
    let shown = fake.slots["dialog"].to_string();
    assert!(shown.contains("Raw Role Data") && shown.contains("\\\"position\\\": 2") && !shown.contains("emojis"), "{shown}");
    fake.menu("role", "7");
    assert!(fake.toasts.iter().any(|t| t.contains("Open the role from a server")));
    let _ = words(&fake.slots["dialog"]);
    fake.assert_clean();
}

#[test]
fn a_long_json_is_cut_into_cells() {
    let body = "x".repeat(300);
    let mut fake = Fake::new("view-raw")
        .answer("messages.get", move |_| ok(json!({ "id": "d:9", "body": body.clone(), "body_raw": body.clone(), "attachments": (0..4000).map(|i| json!({ "name": format!("file-{i}.png") })).collect::<Vec<_>>() })))
        .start();
    fake.menu("message", "d:9");
    let shown = fake.slots["dialog"].to_string();
    assert!(shown.contains("cut short"), "the 4000 files don't fit");
    fake.click("dialog", "copy_data", "");
    assert!(fake.last("clipboard.write")["text"].as_str().unwrap().contains("file-3999.png"), "copy holds everything");
    fake.assert_clean();
}
