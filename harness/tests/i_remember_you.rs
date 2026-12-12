//! I Remember You in the helper: people who write to you and the places are
//! kept, shown, searched, exported and forgotten.
use ports_harness::{Fake, words};
use serde_json::json;

fn message(id: &str, author: &str, name: &str) -> serde_json::Value {
    json!({ "id": id, "room": "discord:@me:55", "body": "hi", "at": 1_767_225_600_000u64, "author": { "id": author, "name": name, "display_name": name } })
}

#[test]
fn people_are_remembered_searched_exported_and_forgotten() {
    let mut fake = Fake::new("i-remember-you").start();
    fake.event("message_create", Some("discord:@me:55"), Some("11"), false, message("d:1", "11", "ada"));
    fake.event("message_create", Some("discord:@me:55"), Some("11"), false, message("d:2", "11", "ada"));
    fake.event("message_create", Some("discord:@me:55"), Some("22"), false, message("d:3", "22", "bo"));
    fake.event("message_create", Some("discord:@me:55"), Some("7"), true, json!({ "id": "d:4", "room": "discord:@me:55", "body": "yo", "at": 5, "author": { "id": "7", "name": "me", "own": true } }));
    fake.event("message_create", Some("discord:900:56"), Some("33"), false, json!({ "id": "d:5", "room": "discord:900:56", "body": "hey", "at": 6, "author": { "id": "33", "name": "cy" } }));
    fake.tick("save");
    assert_eq!(fake.storage["people"]["11"]["count"], 2);
    // A server's "(id)" copies it.
    assert!(fake.slots["settings.page"].to_string().contains("copy-server.900"));
    fake.click("settings.page", "copy-server.900", "");
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "900" }));
    assert_eq!(fake.last("ui.toast")["text"], "Server ID copied to clipboard");
    assert!(fake.storage["people"].get("7").is_none(), "not yourself");
    let page = words(&fake.slots["settings.page"]);
    assert!(page.contains("ada") && page.contains("bo") && page.contains("Direct Messages"), "{page}");
    fake.set_widget("settings.page", "search", "bo", "");
    let shown = words(&fake.slots["settings.page"]);
    assert!(shown.contains("bo") && fake.slots["settings.page"].to_string().contains("updated at 2026-01-01"), "{shown}");
    // A click on a row copies the ID, as the original's ID does; the
    // profile button opens the profile.
    fake.click("settings.page", "copy-user.11", "");
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "11" }));
    assert_eq!(fake.last("ui.toast")["text"], "User ID copied to clipboard");
    fake.click("settings.page", "profile.11", "");
    assert_eq!(fake.last("ui.open_profile")["person"], "11");
    fake.command("remember", json!({ "search": "ada" }));
    assert!(words(&fake.slots["dialog"]).contains("ada"));
    fake.click("settings.page", "export", "");
    let saved = fake.last("files.save");
    assert!(saved["text"].as_str().unwrap().contains("\"ada\""), "{saved}");
    fake.set_widget("settings.page", "search", "", "");
    // Everyone, grouped as the page is.
    fake.command("remember", json!({}));
    let dialog = words(&fake.slots["dialog"]);
    assert!(dialog.contains("Direct Messages") && dialog.contains("Server 900") && dialog.contains("cy"), "{dialog}");
    fake.keep_drawings("i-remember-you");
    fake.click("settings.page", "forget", "");
    assert!(fake.storage.get("people").is_some(), "the first click asks");
    assert!(fake.slots["settings.page"].to_string().contains("can't be undone"));
    fake.click("settings.page", "keep", "");
    assert!(words(&fake.slots["settings.page"]).contains("Forget everything"));
    fake.click("settings.page", "forget", "");
    fake.click("settings.page", "forget", "");
    assert!(fake.storage.get("people").is_none());
    fake.assert_clean();
}
