//! Toast Notifications in the helper: DMs, mentions and listed channels toast,
//! the rest and the open conversation don't, and Open jumps to the message.
use ports_harness::{Fake, ok, words};
use serde_json::json;

fn message(id: &str, room: &str, author: &str, mention: bool) -> serde_json::Value {
    json!({ "id": id, "room": room, "body": "hello there", "at": 1, "mentions_me": mention,
            "author": { "id": author, "name": "ada", "display_name": "Ada" } })
}

#[test]
fn the_right_messages_toast() {
    let mut fake = Fake::new("toast-notifications")
        .setting("channels", json!("77"))
        .setting("ignored", json!("666"))
        .answer("servers.list", |_| ok(json!([{ "id": "5", "name": "Lantern", "muted": false }])))
        .answer("rooms.get", |_| ok(json!({ "id": "discord:5:77", "name": "general", "network": "discord" })))
        .start();
    fake.event("room_selected", Some("discord:@me:9"), None, true, json!({}));
    fake.event("message_create", Some("discord:@me:3"), Some("1"), false, message("m1", "discord:@me:3", "1", false));
    assert!(words(&fake.slots["toast"]).contains("Ada"), "a DM toasts");
    fake.event("message_create", Some("discord:5:6"), Some("1"), false, message("m2", "discord:5:6", "1", false));
    assert!(!fake.slots["toast"].to_string().contains("general"), "a plain channel doesn't");
    fake.event("message_create", Some("discord:5:77"), Some("1"), false, message("m3", "discord:5:77", "1", false));
    assert!(fake.slots["toast"].to_string().contains("Lantern \u{203a} #general"), "a listed channel does, under its server and channel: {}", fake.slots["toast"]);
    fake.event("message_create", Some("discord:5:6"), Some("1"), false, message("m4", "discord:5:6", "1", true));
    fake.event("message_create", Some("discord:@me:3"), Some("666"), false, message("m5", "discord:@me:3", "666", false));
    fake.event("message_create", Some("discord:@me:9"), Some("1"), false, message("m6", "discord:@me:9", "1", false));
    let drawn = fake.slots["toast"].to_string();
    assert!(drawn.contains("open.3"), "the mention toasted, and the ignored user, the open DM and own messages did not: {drawn}");
    assert!(!drawn.contains("open.4"), "{drawn}");
    fake.click("toast", "open.3", "");
    assert_eq!(fake.last("messages.jump_to"), json!({ "room": "discord:5:6", "message": "m4" }));
    fake.assert_clean();
}

fn rich(id: &str, room: &str, author: &str, name: &str, body: &str) -> serde_json::Value {
    json!({ "id": id, "room": room, "body": body, "at": 1, "mentions_me": true,
            "author": { "id": author, "name": name.to_lowercase(), "display_name": name,
                        "avatar": format!("https://cdn.discordapp.com/avatars/{author}/a.png") } })
}

#[test]
fn three_toasts_for_the_screenshot() {
    let mut fake = Fake::new("toast-notifications")
        .answer("servers.list", |_| ok(json!([{ "id": "5", "name": "Design Club", "muted": false }])))
        .answer("rooms.get", |_| ok(json!({ "id": "discord:5:77", "name": "design-feedback-and-critique", "network": "discord" })))
        .start();
    fake.event("room_selected", Some("discord:@me:9"), None, true, json!({}));
    fake.event("message_create", Some("discord:@me:3"), Some("1"), false, rich("m1", "discord:@me:3", "1", "Marcus", "are you coming tonight?"));
    fake.event("message_create", Some("discord:5:77"), Some("2"), false, rich("m2", "discord:5:77", "2", "Priya", "@you the new mockups look great, but the spacing on the settings page feels a bit tight on small screens, can you have a look before Friday?"));
    fake.event("message_create", Some("discord:@me:4"), Some("3"), false, rich("m3", "discord:@me:4", "3", "Bartholomew Featherstonehaugh-Wright", "sent you the files"));
    assert_eq!(fake.slots["toast"]["rows"].as_array().unwrap().len(), 5, "three rows, a divider between each");
    let drawn = fake.slots["toast"].to_string();
    assert!(drawn.contains("cdn.discordapp.com/avatars/2/a.png") && drawn.contains("\"width\":40") && !drawn.contains("\"width\":24"),
        "every row keeps its picture's box, the server and channel a muted first line: {drawn}");
    fake.keep_drawings("toast-notifications");
    fake.assert_clean();
}

#[test]
fn the_settings_page_shows_an_example() {
    let mut fake = Fake::new("toast-notifications")
        .answer("account.me", |_| ok(json!({ "id": "9", "name": "wren" })))
        .start();
    assert!(words(&fake.slots["settings.page"]).contains("Show example"));
    fake.click("settings.page", "example", "");
    assert!(words(&fake.slots["toast"]).contains("Example Notification"));
    fake.click("toast", "open.1", "");
    assert!(fake.called_with("messages.jump_to").is_empty(), "the example opens nothing");
    fake.assert_clean();
}

#[test]
fn notify_for_is_picked_by_name_and_friends_in_servers_toast() {
    let mut fake = Fake::new("toast-notifications")
        .setting("channels", json!("55"))
        .answer("rooms.list", |_| ok(json!([{ "id": "discord:1:66", "name": "art", "network": "discord", "server": "1" }])))
        .answer("servers.list", |_| ok(json!([{ "id": "1", "name": "Cool", "muted": false }])))
        .answer("rooms.get", |payload| ok(json!({ "id": payload["room"], "name": "art", "network": "discord", "server": "1" })))
        .answer("people.friends", |_| ok(json!([{ "id": "777", "name": "pal" }])))
        .start();
    fake.click("settings.page", "#opened", "");
    let page = ports_harness::words(&fake.slots["settings.page"]);
    assert!(page.contains("Notify For") && page.contains("#art \u{b7} Cool") && page.contains("Show example"), "{page}");
    fake.click("settings.page", "channels.add", "");
    assert_eq!(fake.last("settings.set"), json!({ "key": "channels", "value": "55, 66" }));
    fake.event("message_create", Some("discord:1:2"), Some("777"), false,
        json!({ "id": "d:1", "room": "discord:1:2", "body": "hi from a friend", "at": 1, "author": { "id": "777", "name": "pal" } }));
    assert!(fake.slots.get("toast").is_some_and(|toast| toast.to_string().contains("hi from a friend")), "Friend Server Notifications is on by default");
    fake.keep_drawings("toast-notifications-page");
    fake.assert_clean();
}

#[test]
fn away_is_yapfasts_own_notification_and_there_is_no_system_one() {
    let mut fake = Fake::new("toast-notifications")
        .answer("servers.list", |_| ok(json!([])))
        .start();
    fake.event("room_selected", Some("discord:@me:9"), None, true, json!({}));
    fake.event("app_focus", None, None, false, json!({ "focused": false }));
    fake.event("message_create", Some("discord:@me:3"), Some("1"), false, message("m1", "discord:@me:3", "1", false));
    assert!(!fake.slots.contains_key("toast"), "away: Yapfast's own desktop notification tells the person");
    fake.change(json!({ "when_away": true }));
    fake.event("message_create", Some("discord:@me:3"), Some("1"), false, message("m2", "discord:@me:3", "1", false));
    assert!(words(&fake.slots["toast"]).contains("Ada"), "asked for, the toast shows away too");
    assert!(fake.called_with("notify.send").is_empty(), "no system notification from the port");
    fake.assert_clean();
}

#[test]
fn a_mention_and_a_date_read_as_the_real_name_and_day() {
    let mut fake = Fake::new("toast-notifications")
        .answer("people.get", |payload| match payload["person"].as_str() {
            Some("42") => ok(json!({ "id": "42", "name": "juno", "display_name": "Juno" })),
            _ => ports_harness::denied("no such person"),
        })
        .start();
    fake.event("room_selected", Some("discord:@me:9"), None, true, json!({}));
    // 12:00 UTC on 1 Jan 2026 is that day in every time zone.
    let body = "hi <@42> and <@99> on <t:1767268800:D>";
    fake.event("message_create", Some("discord:@me:3"), Some("77"), false, message_with("m1", "discord:@me:3", "77", "Zed", body));
    let drawn = fake.slots["toast"].to_string();
    assert!(drawn.contains("hi @Juno and @user on 1 Jan 2026"), "{drawn}");
    // Zed has spoken, so a later mention of Zed has the name.
    fake.event("message_create", Some("discord:@me:4"), Some("78"), false, message_with("m2", "discord:@me:4", "78", "Kim", "ping <@77>"));
    let drawn = fake.slots["toast"].to_string();
    assert!(drawn.contains("ping @Zed"), "{drawn}");
    assert!(!drawn.contains("someone") && !drawn.contains("a date"), "{drawn}");
    fake.assert_clean();
}

fn message_with(id: &str, room: &str, author: &str, name: &str, body: &str) -> serde_json::Value {
    json!({ "id": id, "room": room, "body": body, "at": 1, "mentions_me": false,
            "author": { "id": author, "name": name.to_lowercase(), "display_name": name } })
}
