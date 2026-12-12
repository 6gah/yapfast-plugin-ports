//! Whitelisted Emojis in the helper: the `:` suggestions hold only the
//! allowed custom emoji, and the list changes from menus and the page.
use ports_harness::{Fake, base64, ok, words};
use serde_json::json;

const CATS: &str = "500000000000000005";

#[test]
fn the_suggestions_hold_the_list_and_menus_and_the_page_change_it() {
    let mut fake = Fake::new("whitelisted-emojis")
        .stored("list", json!([{ "id": "111", "name": "kekw", "text": "", "server": CATS, "server_name": "Cats" }]))
        .answer("servers.details", |_| ok(json!({ "roles": [], "stickers": [], "emojis": [
            { "id": "333", "name": "pog", "animated": false, "url": "https://cdn.discordapp.com/emojis/333.png", "available": true },
            { "id": "444", "name": "blob", "animated": true, "url": "https://cdn.discordapp.com/emojis/444.gif", "available": true } ] })))
        .answer("servers.list", |_| ok(json!([{ "id": CATS, "name": "Cats", "muted": false, "muted_channels": [] }])))
        // The file Import picks, read back in one piece: the original's shape.
        .answer("http.read", |_| {
            let file = r#"{"emojis":[{"type":"emoji","id":"","name":"fire","surrogates":"🔥"},{"type":"emoji","id":"555","name":"blobcat","guildId":"9"}]}"#;
            ok(json!({ "data_base64": base64(file.as_bytes()), "offset": 0, "bytes": file.len(), "eof": true }))
        })
        .start();

    // No server's emoji in the suggestions; the allowed one is the plugin's own.
    assert_eq!(fake.picker_options, Some(json!({ "suggest": "unicode" })));
    assert_eq!(fake.suggestions.len(), 1, "{:?}", fake.suggestions);
    assert_eq!(fake.suggestions[0]["name"], "kekw");
    assert_eq!(fake.suggestions[0]["insert"], "<:kekw:111>");
    assert!(!include_str!("../../plugins/whitelisted-emojis/yapfast-plugin.json").contains("\"decorate\""));

    // A reaction's menu allows 😂; a server's allows all its emoji.
    fake.menu("emoji", "😂");
    assert!(fake.toasts.iter().any(|t| t == "Added \"😂\" to the list"), "{:?}", fake.toasts);
    fake.menu("allow-server", CATS);
    assert_eq!(fake.last("servers.details"), json!({ "server": CATS }));
    assert!(fake.toasts.iter().any(|t| t == "Added 2 emojis to the list, 0 already in the list"), "{:?}", fake.toasts);
    let list = fake.storage["list"].as_array().unwrap().clone();
    assert_eq!(list.len(), 4, "{list:?}");
    assert!(list.iter().any(|entry| entry["text"] == "😂") && list.iter().any(|entry| entry["id"] == "444" && entry["server"] == CATS));
    // The server's two emoji are suggested now, the moving one as `<a:...>`.
    let writes: Vec<String> = fake.suggestions.iter().map(|item| item["insert"].as_str().unwrap().to_owned()).collect();
    assert!(writes.contains(&"<:kekw:111>".to_owned()) && writes.contains(&"<a:blob:444>".to_owned()) && writes.contains(&"<:pog:333>".to_owned()), "{writes:?}");

    // The page draws the list by group and the pickers.
    fake.input(json!({ "kind": "widget", "slot": "settings.page", "id": "#opened", "value": "", "subject": "" }));
    let page = words(&fake.slots["settings.page"]);
    assert!(page.contains("😂") && page.contains("pog") && page.contains("Cats emojis") && page.contains("Default emojis") && page.contains("Server"), "{page}");
    fake.click("settings.page", "rmgroup.0", "");
    assert_eq!(fake.storage["list"].as_array().unwrap().len(), 1);
    fake.set_widget("settings.page", "typed", "ok 👍🏽 and 🔥", "");
    fake.click("settings.page", "add.typed", "");
    assert!(fake.toasts.iter().any(|t| t == "Added 2 emojis to the list, 0 already in the list"));
    // The switches are the settings' own form, at the page's top level.
    let forms = fake.slots["settings.page"]["rows"].as_array().unwrap().iter().filter(|row| row["cells"][0]["kind"] == "settings_form").count();
    assert_eq!(forms, 1);
    // Server Emojis off: Yapfast's own suggestions are back.
    fake.change(json!({ "custom": false }));
    assert_eq!(fake.picker_options, None);
    assert!(fake.suggestions.is_empty());
    fake.keep_drawings("whitelisted-emojis");

    // Export hands the list to the save dialog in the original's shape.
    fake.click("settings.page", "export", "");
    let saved = fake.waiting("files.save");
    assert_eq!(saved[0]["name"], "whitelisted-emojis.json");
    assert!(saved[0]["text"].as_str().unwrap().contains("\"surrogates\": \"👍🏽\""));
    fake.finish("files.save", ok(json!({ "saved": true, "name": "whitelisted-emojis.json" })));

    // Import opens a file behind the click, reads it and replaces the list.
    fake.click("settings.page", "import", "");
    assert!(words(&fake.slots["dialog"]).contains("This will overwrite your current whitelist."));
    fake.click("dialog", "import.yes", "");
    assert_eq!(fake.waiting("files.open")[0]["extensions"], json!(["json"]));
    fake.finish("files.open", ok(json!({ "opened": true, "body": 7, "name": "list.json", "bytes": 120, "type": "application/json" })));
    assert_eq!(fake.last("http.read")["body"], 7);
    assert_eq!(fake.last("http.release"), json!({ "body": 7 }));
    assert!(fake.toasts.iter().any(|t| t == "Successfully imported emojis"), "{:?}", fake.toasts);
    let list = fake.storage["list"].as_array().unwrap();
    assert!(list.len() == 2 && list.iter().any(|e| e["text"] == "🔥") && list.iter().any(|e| e["id"] == "555"), "{list:?}");
    fake.assert_clean();
}

#[test]
fn a_server_with_many_emoji_is_searched() {
    let mut fake = Fake::new("whitelisted-emojis")
        .answer("servers.list", |_| ok(json!([{ "id": CATS, "name": "Cats", "muted": false, "muted_channels": [] }])))
        .answer("servers.details", |_| {
            let emojis: Vec<serde_json::Value> = (0..100).map(|n| json!({ "id": format!("{}", 1000 + n), "name": format!("cat{n}"), "animated": false, "url": "", "available": true })).collect();
            ok(json!({ "roles": [], "stickers": [], "emojis": emojis }))
        })
        .start();
    fake.input(json!({ "kind": "widget", "slot": "settings.page", "id": "#opened", "value": "", "subject": "" }));
    let page = words(&fake.slots["settings.page"]);
    assert!(page.contains("36 more: search to find them.") && !page.contains(":cat99:"), "{page}");
    fake.set_widget("settings.page", "find.emoji", "cat99", "");
    fake.click("settings.page", "add.emoji", "");
    assert_eq!(fake.storage["list"][0]["id"], "1099");
    fake.assert_clean();
}

#[test]
fn show_toasts_off_becomes_disable_toasts_once() {
    let mut fake = Fake::new("whitelisted-emojis").setting("toasts", json!(false)).start();
    assert_eq!(fake.last("settings.set"), json!({ "key": "disable_toasts", "value": true }));
    assert_eq!(fake.storage["kit.migrated.toasts.disable_toasts"], json!(true));
    fake.assert_clean();
    let mut again = Fake::new("whitelisted-emojis").setting("toasts", json!(false)).stored("kit.migrated.toasts.disable_toasts", json!(true)).start();
    assert!(again.called_with("settings.set").is_empty(), "only once");
    again.assert_clean();
}
