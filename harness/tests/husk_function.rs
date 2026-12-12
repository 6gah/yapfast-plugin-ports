//! Husk, function pass: the exact `messages.react` payload for real item ids and rooms.
use ports_harness::{Fake, ok, real};
use serde_json::json;

#[test]
fn the_react_call_carries_name_colon_id_and_the_item() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let mut fake = Fake::new("husk").start();
    fake.event("room_selected", Some(&room), None, false, real::room_view(&room, "general"));
    fake.click("message.actions", "react", &real::message_id(real::MESSAGE));
    // The host wants `name:id` (never `<:name:id>` or `:name:`).
    assert_eq!(fake.last("messages.react"), json!({ "room": room, "message": "d:1400000000000000001", "emoji": "husk:1026532993923293184", "add": true }));
    fake.menu("husk", &real::menu_message(real::MESSAGE));
    assert_eq!(fake.last("messages.react")["message"], "d:1400000000000000001");
    let emoji = fake.last("messages.react")["emoji"].as_str().unwrap().to_owned();
    assert!(!emoji.contains('<') && !emoji.starts_with(':'), "{emoji}");
}

#[test]
fn a_dm_room_and_a_plain_emoji() {
    let dm = real::dm_room(real::DM_CHANNEL);
    let mut fake = Fake::new("husk").setting("emoji_name", json!("🗿")).setting("emoji_id", json!("")).start();
    fake.event("room_selected", Some(&dm), None, false, real::room_view(&dm, "Bob"));
    fake.menu("husk", &real::menu_message(real::MESSAGE));
    assert_eq!(fake.last("messages.react"), json!({ "room": dm, "message": "d:1400000000000000001", "emoji": "🗿", "add": true }));
    // find_in_server in a DM: no server to look in, falls back to the id from settings.
    let mut fake = Fake::new("husk").start();
    fake.event("room_selected", Some(&dm), None, false, real::room_view(&dm, "Bob"));
    fake.menu("husk", &real::menu_message(real::MESSAGE));
    assert_eq!(fake.last("messages.react")["emoji"], "husk:1026532993923293184");
    assert!(fake.called_with("servers.details").is_empty());
}

#[test]
fn find_in_server_uses_the_bare_guild_and_the_servers_own_id() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let mut fake = Fake::new("husk")
        .answer("servers.details", |_| ok(json!({ "roles": [], "stickers": [], "permissions": "0", "emojis": [
            { "id": "999", "name": "husk", "animated": false, "url": "u", "available": true } ] })))
        .start();
    fake.event("room_selected", Some(&room), None, false, real::room_view(&room, "general"));
    assert_eq!(fake.last("servers.details"), json!({ "server": real::GUILD }), "bare guild, which `servers.details` accepts");
    fake.menu("husk", &real::menu_message(real::MESSAGE));
    assert_eq!(fake.last("messages.react")["emoji"], "husk:999");
    fake.change(json!({ "find_in_server": false }));
    fake.menu("husk", &real::menu_message(real::MESSAGE));
    assert_eq!(fake.last("messages.react")["emoji"], "husk:1026532993923293184");
}

#[test]
fn started_after_the_room_was_opened() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let selected = room.clone();
    let mut fake = Fake::new("husk").answer("rooms.selected", move |_| ok(real::room_view(&selected, "general"))).start();
    fake.click("message.actions", "react", &real::message_id(real::MESSAGE));
    assert_eq!(fake.last("messages.react")["room"], json!(room));
}
