//! Copier in the helper: each menu opens a list, the names arrive into it and
//! a click copies.
use ports_harness::{Fake, ok};
use serde_json::json;

#[test]
fn the_list_fills_and_copies() {
    let mut fake = Fake::new("copier")
        .answer("people.get", |_| ok(json!({ "id": "343383572805058560", "name": "ada", "display_name": "Ada" })))
        .answer("servers.list", |_| ok(json!([{ "id": "111111111111111111", "name": "Den" }])))
        .answer("messages.get", |_| ok(json!({ "id": "d:9", "room": "discord:111111111111111111:222222222222222222", "body": "hello\nthere", "at": 1, "author": { "id": "5", "name": "bo" } })))
        .start();
    fake.menu("user", "343383572805058560");
    let shown = fake.slots["dialog"].to_string();
    assert!(shown.contains("<@343383572805058560>") && shown.contains("Display name"), "{shown}");
    assert!(!shown.contains("User ID") && !shown.contains("\"description\":\"343383572805058560\""), "Yapfast's own person menu has Copy ID: {shown}");
    assert!(shown.contains("Profile link") && shown.contains("https://discord.com/users/343383572805058560"), "{shown}");
    fake.click("dialog", "c0", "");
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "<@343383572805058560>" }));
    fake.event("room_selected", Some("discord:111111111111111111:222222222222222222"), None, true, json!({}));
    fake.menu("message", "d:333333333333333333");
    let shown = fake.slots["dialog"].to_string();
    assert!(shown.contains("Text as a quote") && shown.contains("> hello"), "{shown}");
    for built_in in ["Message ID", "Message link", "Channel ID", "channels/111111111111111111"] {
        assert!(!shown.contains(built_in), "Yapfast's own message menu has {built_in}: {shown}");
    }
    // canary and ptb are the links Yapfast doesn't give.
    fake.change(json!({ "site": "ptb.discord.com" }));
    fake.menu("message", "d:333333333333333333");
    let shown = fake.slots["dialog"].to_string();
    assert!(shown.contains("https://ptb.discord.com/channels/111111111111111111/222222222222222222/333333333333333333"), "{shown}");
    fake.change(json!({ "site": "discord.com" }));
    fake.keep_drawings("copier");
    fake.menu("role", "111111111111111111:123456789012345678");
    let shown = fake.slots["dialog"].to_string();
    assert!(shown.contains("<@&123456789012345678>") && shown.contains("Role ID") && !shown.contains("Server ID"), "{shown}");
    fake.menu("channel", "discord:@me:5");
    let shown = fake.slots["dialog"].to_string();
    assert!(shown.contains("<#5>") && !shown.contains("Channel ID") && !shown.contains("Channel link"), "{shown}");
    fake.menu("server", "discord:111111111111111111");
    let shown = fake.slots["dialog"].to_string();
    assert!(!shown.contains("Server ID") && !shown.contains("Server link") && shown.contains("Den"), "{shown}");
    fake.assert_clean();
}

#[test]
fn custom_formats_and_the_toolbar_button() {
    let mut fake = Fake::new("copier")
        .answer("people.get", |_| ok(json!({ "id": "343383572805058560", "name": "ada", "display_name": "Ada" })))
        .answer("messages.get", |_| ok(json!({ "id": "d:9", "room": "discord:1:2", "body": "hello", "body_raw": "**hello**", "at": 1, "author": { "id": "5", "name": "bo", "display_name": "Bo" } })))
        .answer("servers.details", |_| ok(json!({ "roles": [{ "id": "123456789012345678", "name": "Mod", "colour": "#ff8800", "position": 3 }], "emojis": [], "stickers": [] })))
        .start();
    assert!(fake.slots["message.actions"].to_string().contains("Copy raw message"), "Toolbar Button is on by default");
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("Custom formats") && page.contains("role_custom"), "{page}");
    fake.keep_drawings("copier-page");
    fake.menu("user", "343383572805058560");
    let shown = fake.slots["dialog"].to_string();
    assert!(shown.contains("Custom Format") && shown.contains("**Ada** - Created at: `"), "{shown}");
    fake.click("dialog", "custom", "");
    assert!(fake.last("clipboard.write")["text"].as_str().unwrap().starts_with("**Ada** - Created at: `"));
    fake.menu("role", "111111111111111111:123456789012345678");
    assert!(fake.slots["dialog"].to_string().contains("**Mod** - `#ff8800`"), "{}", fake.slots["dialog"]);
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({}));
    fake.click("message.actions", "raw", "d:9");
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "**hello**" }));
    fake.change(json!({ "show_button": false }));
    assert!(!fake.slots.contains_key("message.actions"));
    fake.assert_clean();
}
