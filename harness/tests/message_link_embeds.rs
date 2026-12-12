//! Message Link Embeds in the helper: a link to a message it holds is drawn
//! as a card with a Jump button; one it doesn't hold is asked for.
use ports_harness::{Fake, ok, words};
use serde_json::json;

const LINKED: &str = "333333333333333333";

#[test]
fn linked_messages_are_previewed() {
    let mut fake = Fake::new("message-link-embeds")
        .setting("jump", json!(true))
        .answer("rooms.list", |_| ok(json!([{ "id": "discord:111111111111111111:222222222222222222", "name": "plans", "network": "discord", "server": "111111111111111111" }])))
        .answer("servers.list", |_| ok(json!([{ "id": "111111111111111111", "name": "Fox Den", "icon": "https://cdn.discordapp.com/icons/111111111111111111/a.png" }])))
        .answer("messages.history", |_| ok(json!([{ "id": LINKED, "room": "discord:111111111111111111:222222222222222222",
            "body": "the plan is ready, see you at 5", "at": 1_764_352_920_000_i64,
            "author": { "id": "5", "name": "cy", "display_name": "Cy", "avatar": "https://cdn.discordapp.com/avatars/5/a.png" } }])))
        .start();
    fake.event("room_selected", Some("discord:111111111111111111:222222222222222222"), None, true, json!({}));
    let body = format!("see https://discord.com/channels/111111111111111111/222222222222222222/{LINKED}");
    let decoration = fake.decorate("discord:111111111111111111:222222222222222222", "900", "6", &body, false);
    let card = words(&decoration["tree"]);
    assert!(card.contains("Cy") && card.contains("Server - #plans") && card.contains("the plan is ready") && card.contains("Jump") && decoration.to_string().contains("28 Nov 2025, "), "{card}");
    let rows = &decoration["tree"]["rows"];
    assert_eq!(rows[0]["cells"][0]["kind"], "image", "the server's icon: {decoration}");
    assert_eq!(rows[0]["cells"][1], json!({ "kind": "muted", "text": "Server - #plans" }));
    let author = &rows[1]["cells"][0];
    assert_eq!((author["kind"].as_str(), author["small"].as_bool(), author["width"].as_u64()), (Some("item"), Some(true), Some(24)), "{author}");
    assert_eq!(author["src"], "https://cdn.discordapp.com/avatars/5/a.png");
    fake.keep_drawings("message-link-embeds");
    fake.click("message", "jump", "900");
    assert_eq!(fake.last("messages.jump_to"), json!({ "room": "discord:111111111111111111:222222222222222222", "message": LINKED }));
    let unknown = fake.decorate("discord:1:2", "901", "6", "https://discord.com/channels/111111111111111111/222222222222222222/444444444444444444", false);
    assert!(unknown.get("tree").is_none());
    assert_eq!(fake.last("messages.get")["message"], "444444444444444444");
    fake.assert_clean();
}

#[test]
fn a_message_from_another_channel_arrives_later_and_redraws() {
    let mut fake = Fake::new("message-link-embeds")
        .answer("messages.get", |_| ports_harness::pending("later"))
        .start();
    let body = "https://discord.com/channels/111111111111111111/999999999999999999/888888888888888888";
    let first = fake.decorate("discord:1:2", "d:5", "6", body, false);
    assert!(first.get("tree").is_none());
    fake.finish("messages.get", ok(json!({ "id": "888888888888888888", "room": "discord:111111111111111111:999999999999999999",
        "body": "from elsewhere", "at": 0, "author": { "id": "7", "name": "dee" } })));
    assert_eq!(fake.called_with("ui.redecorate").len(), 1);
    let again = fake.decorate("discord:1:2", "d:5", "6", body, false);
    assert!(words(&again["tree"]).contains("from elsewhere"));
}

const ROOM: &str = "discord:111111111111111111:222222222222222222";

fn listing() -> Fake {
    Fake::new("message-link-embeds")
        .answer("rooms.list", |_| ok(json!([{ "id": ROOM, "name": "plans", "network": "discord", "server": "111111111111111111" }])))
        .answer("servers.list", |_| ok(json!([{ "id": "111111111111111111", "name": "Fox Den", "muted": false }])))
        .answer("account.me", |_| ok(json!({ "id": "1", "name": "Me", "username": "me", "trusted": true })))
        .answer("people.friends", |_| ok(json!([{ "id": "6", "name": "Bob", "username": "bob" }])))
        .answer("people.members", |_| ok(json!([])))
        .answer("messages.history", |_| ok(json!([{ "id": LINKED, "room": ROOM,
            "body": "the plan is ready", "at": 0, "author": { "id": "5", "name": "cy", "display_name": "Cy" } }])))
        .start()
}

#[test]
fn the_lists_are_picked_and_list_mode_decides() {
    let mut fake = listing();
    fake.event("room_selected", Some(ROOM), None, true, json!({}));
    let body = format!("see https://discord.com/channels/111111111111111111/222222222222222222/{LINKED}");
    let page = fake.slots["settings.page"].to_string();
    for words in ["\"Previews\"", "\"Lists\"", "automod_embeds", "list_mode", "scope.pick.servers", "people.pick", "\"Clear the linked message cache\""] {
        assert!(page.contains(words), "{words}: {page}");
    }
    assert!(!page.contains("scope.mode") && !page.contains("people.mode"), "List mode is the manifest's");
    assert!(fake.decorate(ROOM, "900", "6", &body, false).get("tree").is_some());

    // Blacklist Bob (who posts the link): his links get no preview.
    fake.set_widget("settings.page", "people.pick", "Bob", "");
    fake.click("settings.page", "people.add", "");
    assert_eq!(fake.storage["people"]["people"][0]["id"], "6");
    assert!(fake.decorate(ROOM, "901", "6", &body, false).is_null(), "Bob is blacklisted");
    assert!(fake.decorate(ROOM, "902", "7", &body, false).get("tree").is_some(), "someone else's link");

    // Whitelist: only what is listed. Bob's links, or links into Fox Den.
    fake.change(json!({ "list_mode": "whitelist" }));
    assert!(fake.decorate(ROOM, "903", "6", &body, false).get("tree").is_some());
    assert!(fake.decorate(ROOM, "904", "7", &body, false).is_null());
    fake.set_widget("settings.page", "scope.pick.servers", "Fox Den", "");
    fake.click("settings.page", "scope.add.servers", "");
    assert_eq!(fake.storage["scope"]["servers"][0]["id"], "111111111111111111");
    assert!(fake.decorate(ROOM, "905", "7", &body, false).get("tree").is_some(), "Fox Den is listed");

    // Automod embeds: no avatar row, the name before the words.
    fake.change(json!({ "automod_embeds": "always" }));
    let card = fake.decorate(ROOM, "906", "7", &body, false);
    let rows = card["tree"]["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 2, "{card}");
    assert_eq!(rows[1]["cells"][0]["text"], "**Cy**: the plan is ready");
    fake.keep_drawings("message-link-embeds-lists");

    // The cache clears, and the message is asked for again.
    fake.click("settings.page", "clear", "");
    assert!(fake.toasts.iter().any(|toast| toast.contains("Cleared the linked message cache")), "{:?}", fake.toasts);
    fake.decorate(ROOM, "907", "7", &body, false);
    assert_eq!(fake.last("messages.get")["message"], LINKED);
    fake.assert_clean();
}
