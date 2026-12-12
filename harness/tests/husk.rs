//! Husk in the helper: the hover bar button and the menu row react.
use ports_harness::{Fake, ok, words};
use serde_json::json;

#[test]
fn the_button_reacts_with_the_emoji() {
    let mut fake = Fake::new("husk").start();
    assert!(words(&fake.slots["message.actions"]).contains("Husk"));
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({ "id": "discord:1:2", "name": "general" }));
    fake.click("message.actions", "react", "d:555");
    assert_eq!(fake.last("messages.react"), json!({ "room": "discord:1:2", "message": "d:555", "emoji": "husk:1026532993923293184", "add": true }));
    fake.keep_drawings("husk");
    fake.change(json!({ "emoji_name": "🗿", "emoji_id": "" }));
    fake.menu("husk", "d:556");
    assert_eq!(fake.last("messages.react")["emoji"], "🗿");
    fake.assert_clean();
}

#[test]
fn find_in_server_and_the_page_picker() {
    let mut fake = Fake::new("husk")
        .answer("servers.list", |_| ok(json!([{ "id": "1", "name": "Vencord", "muted": false }])))
        .answer("servers.details", |_| ok(json!({ "roles": [], "stickers": [], "permissions": "0", "emojis": [
            { "id": "999", "name": "husk", "animated": false, "url": "u", "available": true },
            { "id": "888", "name": "moyai", "animated": true, "url": "u", "available": true }
        ] })))
        .start();
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({ "id": "discord:1:2", "name": "general" }));
    fake.click("message.actions", "react", "d:1");
    assert_eq!(fake.last("messages.react")["emoji"], "husk:999", "the server's own husk first");
    fake.change(json!({ "find_in_server": false }));
    fake.click("message.actions", "react", "d:2");
    assert_eq!(fake.last("messages.react")["emoji"], "husk:1026532993923293184");
    fake.click("settings.page", "#opened", "");
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains(":moyai:") && page.contains("cdn.discordapp.com/emojis/888.gif"), "{page}");
    fake.set_widget("settings.page", "emoji", ":moyai:", "");
    fake.click("settings.page", "use", "");
    let set = fake.called_with("settings.set");
    assert_eq!(set[set.len() - 2], json!({ "key": "emoji_name", "value": "moyai" }));
    assert_eq!(set[set.len() - 1], json!({ "key": "emoji_id", "value": "888" }));
    fake.keep_drawings("husk-page");
    fake.assert_clean();
}
