//! Favorite Anything in the helper: a message's link is favourited from its
//! menu, drawn in the picker tab, inserted on a click, and removed.
use ports_harness::{Fake, ok, words};
use serde_json::json;

#[test]
fn favourites_are_kept_and_used() {
    let mut fake = Fake::new("favorite-anything")
        .answer("messages.get", |_| ok(json!({ "id": "7", "room": "discord:1:2", "body": "lol https://tenor.com/view/cat-dance-123", "at": 0,
            "author": { "id": "1", "name": "zoe" } })))
        .start();
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({}));
    fake.menu("favourite", "7");
    assert_eq!(fake.toasts.last().unwrap(), "Added 1 to Favourites");
    fake.command("fav", json!({ "what": "¯\\_(ツ)_/¯", "folder": "Faces" }));
    let tab = words(&fake.slots["picker.tab"]);
    assert!(tab.contains("tenor.com/view/cat-dance-123") && tab.contains("Faces"), "{tab}");
    fake.keep_drawings("favorite-anything");
    fake.click("picker.tab", "use.0", "discord:1:2");
    assert_eq!(fake.last("composer.insert"), json!({ "room": "discord:1:2", "text": "https://tenor.com/view/cat-dance-123 " }));
    fake.click("picker.tab", "del.0", "discord:1:2");
    fake.click("dialog", "confirm.ok", "");
    assert_eq!(fake.storage["all"].as_array().unwrap().len(), 1);
    fake.assert_clean();
}

#[test]
fn files_are_favourited_and_sent_again() {
    let mut fake = Fake::new("favorite-anything")
        .answer("messages.get", |_| ok(json!({ "id": "d:8", "room": "discord:1:2", "body": "", "at": 0, "author": { "id": "1", "name": "zoe" },
            "attachments": [{ "id": "a", "name": "cat.gif", "bytes": 3, "media": "discord://att/a" }] })))
        .answer("media.get", |_| ok(json!({ "bytes": 3, "bytes_base64": "R0lG" })))
        .start();
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({}));
    fake.menu("favourite", "d:8");
    assert!(words(&fake.slots["picker.tab"]).contains("cat.gif"));
    fake.click("picker.tab", "use.0", "discord:1:2");
    let sent = fake.last("messages.send");
    assert_eq!(sent["attachments"], json!([{ "name": "cat.gif", "bytes_base64": "R0lG" }]));
}

#[test]
fn remove_asks_first_and_the_page_imports_exports_and_resets() {
    let mut fake = Fake::new("favorite-anything")
        .stored("all", json!([{ "text": "https://a.example/1", "folder": "B" }, { "text": "https://a.example/2", "folder": "A" }]))
        .answer("files.save", |_| ok(json!({ "saved": true, "name": "favourites.json" })))
        .answer("files.open", |_| ok(json!({ "opened": true, "body": 9, "name": "f.json", "bytes": 60, "type": "application/json" })))
        .answer("http.read", |_| ok(json!({ "data_base64": "eyJmYXZvdXJpdGVzIjpbeyJ0ZXh0IjoiaHR0cHM6Ly9iIiwiZm9sZGVyIjoiRiJ9XX0=", "eof": true })))
        .start();
    // GifCollections asks before a delete unless told to skip it.
    fake.click("picker.tab", "del.0", "discord:1:2");
    assert!(words(&fake.slots["dialog"]).contains("Are you sure?"));
    assert_eq!(fake.storage["all"].as_array().unwrap().len(), 2);
    fake.click("dialog", "confirm.ok", "");
    assert_eq!(fake.storage["all"].as_array().unwrap().len(), 1);
    // The page: the manifest's form, then Import / Export / Reset.
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("settings_form") && page.contains("Export collections"), "{page}");
    fake.click("settings.page", "export", "");
    assert!(fake.last("files.save")["text"].as_str().unwrap().contains("https://a.example/2"));
    fake.click("settings.page", "import", "");
    assert!(words(&fake.slots["dialog"]).contains("overwrite"));
    fake.click("dialog", "confirm.ok", "");
    assert_eq!(fake.storage["all"], json!([{ "text": "https://b", "folder": "F" }]));
    assert!(!fake.called_with("http.release").is_empty());
    fake.click("settings.page", "reset", "");
    fake.click("dialog", "confirm.ok", "");
    assert_eq!(fake.storage["all"], json!([]));
    fake.keep_drawings("favorite-anything-page");
    fake.assert_clean();
}

#[test]
fn folders_sort_and_duplicates_follow_the_settings() {
    let mut fake = Fake::new("favorite-anything")
        .setting("prevent_duplicates", json!(false))
        .setting("folder_order", json!("desc"))
        .setting("copy_button", json!(true))
        .setting("skip_confirm", json!(true))
        .start();
    fake.command("fav", json!({ "what": "x", "folder": "Alpha" }));
    fake.command("fav", json!({ "what": "x", "folder": "Beta" }));
    let tab = words(&fake.slots["picker.tab"]);
    assert!(tab.find("Beta").unwrap() < tab.find("Alpha").unwrap(), "{tab}");
    assert!(tab.contains("Copy link"));
    fake.click("picker.tab", "copy.0", "discord:1:2");
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "x" }));
    fake.click("picker.tab", "del.0", "discord:1:2");
    assert_eq!(fake.storage["all"].as_array().unwrap().len(), 1, "skipped the dialog");
}

#[test]
fn the_settings_page_is_in_sections() {
    let fake = ports_harness::Fake::new("favorite-anything").start();
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("settings_form") && page.contains("\"The tab\""), "{page}");
    fake.keep_drawings("favorite-anything-settings");
}
