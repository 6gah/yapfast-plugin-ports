//! Ping Notifications in the helper: mentions and DMs draw a readable card
//! while Yapfast is in front, and never a system notification (Yapfast's own
//! does that).
use ports_harness::{Fake, ok};
use serde_json::json;

fn message(room: &str, body: &str, mentions_me: bool) -> serde_json::Value {
    json!({ "id": "d:1", "room": room, "body": body, "at": 1, "mentions_me": mentions_me,
        "author": { "id": "123456789012345678", "name": "ada", "display_name": "Ada" } })
}

fn fake() -> Fake {
    Fake::new("ping-notifications")
        .answer("rooms.get", |payload| ok(json!({ "id": payload["room"], "name": "general", "network": "discord" })))
        .start()
}

/// The cards on screen: a row each with a divider between.
fn cards(fake: &Fake) -> usize {
    fake.slots.get("toast").map_or(0, |tree| (tree["rows"].as_array().map_or(0, Vec::len) + 1) / 2)
}

fn shown(fake: &Fake) -> String {
    fake.slots.get("toast").map(ToString::to_string).unwrap_or_default()
}

#[test]
fn a_mention_is_one_readable_card() {
    let mut fake = fake();
    fake.event("message_create", Some("discord:1:2"), Some("123456789012345678"), false,
        message("discord:1:2", "hey <@123456789012345678> look <:cat:623456789012345678>", true));
    let card = shown(&fake);
    assert!(card.contains("Ada in general") && card.contains("hey @ada look :cat:"), "{card}");
    assert!(fake.called_with("notify.send").is_empty(), "Yapfast's own notification does the system one");
    fake.click("toast", "open.1", "");
    assert_eq!(fake.last("messages.jump_to"), json!({ "room": "discord:1:2", "message": "d:1" }));
    fake.keep_drawings("ping-notifications");
    fake.assert_clean();
}

#[test]
fn dms_show_and_plain_server_messages_do_not() {
    let mut fake = fake();
    fake.event("message_create", Some("discord:1:2"), None, false, message("discord:1:2", "just talking", false));
    assert_eq!(cards(&fake), 0);
    fake.event("message_create", Some("discord:@me:3"), None, false, message("discord:@me:3", "hello", false));
    assert_eq!(cards(&fake), 1);
    assert!(shown(&fake).contains("Ada in general"), "{}", shown(&fake));
    assert!(fake.called_with("notify.send").is_empty());
}

#[test]
fn the_open_conversation_and_own_messages_are_left_unless_asked() {
    let mut fake = fake();
    fake.event("room_selected", Some("discord:@me:3"), None, true, json!({ "id": "discord:@me:3", "name": "Ada" }));
    fake.event("message_create", Some("discord:@me:3"), None, false, message("discord:@me:3", "hello", false));
    assert_eq!(cards(&fake), 0);
    let mut loud = Fake::new("ping-notifications").setting("show_in_active", json!(true)).setting("length", json!(40)).start();
    loud.event("room_selected", Some("discord:@me:3"), None, true, json!({ "id": "discord:@me:3", "name": "Ada" }));
    loud.event("message_create", Some("discord:@me:3"), None, false, message("discord:@me:3", &"long ".repeat(30), false));
    assert_eq!(cards(&loud), 1);
    assert!(shown(&loud).contains('…'), "{}", shown(&loud));
    loud.event("message_create", Some("discord:@me:3"), None, true, message("discord:@me:3", "mine", false));
    assert_eq!(cards(&loud), 1);
}

#[test]
fn away_is_yapfasts_own_notification_unless_asked() {
    let mut fake = fake();
    fake.event("app_focus", None, None, false, json!({ "focused": false }));
    fake.event("message_create", Some("discord:1:2"), None, false, message("discord:1:2", "ping", true));
    assert_eq!(cards(&fake), 0, "away: Yapfast's own desktop notification tells the person");
    fake.change(json!({ "when_away": true }));
    fake.event("message_create", Some("discord:1:2"), None, false, message("discord:1:2", "ping", true));
    assert_eq!(cards(&fake), 1);
    assert!(fake.called_with("notify.send").is_empty());
}

#[test]
fn friends_in_servers_and_muted_places() {
    let mut fake = Fake::new("ping-notifications")
        .setting("friends", json!(true))
        .answer("rooms.get", |payload| ok(json!({ "id": payload["room"], "name": "general", "network": "discord" })))
        .answer("people.friends", |_| ok(json!([{ "id": "123456789012345678", "name": "ada" }])))
        .answer("servers.list", |_| ok(json!([{ "id": "9", "name": "Loud", "muted": true }, { "id": "1", "name": "Calm", "muted": false, "muted_channels": ["5"] }])))
        .start();
    fake.event("message_create", Some("discord:1:2"), None, false, message("discord:1:2", "just talking", false));
    assert!(shown(&fake).contains("just talking"), "a friend in a server: {}", shown(&fake));
    let before = cards(&fake);
    fake.event("message_create", Some("discord:9:2"), None, false, message("discord:9:2", "in a muted server", true));
    fake.event("message_create", Some("discord:1:5"), None, false, message("discord:1:5", "in a muted channel", true));
    assert_eq!(cards(&fake), before, "Ignore Muted is on by default");
    fake.change(json!({ "ignore_muted": false }));
    fake.event("message_create", Some("discord:9:2"), None, false, message("discord:9:2", "in a muted server", true));
    assert_eq!(cards(&fake), before + 1);
    fake.assert_clean();
}

#[test]
fn the_card_has_the_avatar_and_a_click_opens_the_message() {
    let mut fake = Fake::new("ping-notifications")
        .answer("rooms.get", |payload| {
            let name = if payload["room"] == "discord:@me:3" { "Bo" } else { "general" };
            ok(json!({ "id": payload["room"], "name": name, "network": "discord" }))
        })
        .start();
    let mut first = message("discord:1:2", "<@123456789012345678> the new mockups look great, can you check before Friday?", true);
    first["author"]["avatar"] = json!("https://cdn.discordapp.com/avatars/123456789012345678/a.png");
    fake.event("message_create", Some("discord:1:2"), None, false, first);
    assert!(fake.called_with("notify.send").is_empty(), "no system notification");
    let toast = fake.slots["toast"].to_string();
    assert!(toast.contains("Ada in general") && toast.contains("@ada the new mockups"), "{toast}");
    assert!(toast.contains("cdn.discordapp.com/avatars/123456789012345678/a.png") && toast.contains("\"width\":40"), "{toast}");
    let mut second = message("discord:@me:3", "hey are you around?", false);
    second["id"] = json!("d:2");
    second["author"] = json!({ "id": "223456789012345678", "name": "bo", "display_name": "Bo" });
    fake.event("message_create", Some("discord:@me:3"), None, false, second);
    assert_eq!(fake.slots["toast"]["rows"].as_array().unwrap().len(), 3, "a row each with a divider between");
    assert!(fake.slots["toast"].to_string().contains("Bo in DM"), "a DM named after them is DM, as the original's: {}", fake.slots["toast"]);
    fake.click("toast", "open.1", "");
    assert_eq!(fake.last("messages.jump_to"), json!({ "room": "discord:1:2", "message": "d:1" }));
    fake.assert_clean();
}
