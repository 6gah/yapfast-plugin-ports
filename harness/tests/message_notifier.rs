//! Message Notifier in the helper: chosen people toast, others don't.
use ports_harness::{Fake, words};
use serde_json::json;

fn message(id: &str, room: &str, author: &str) -> serde_json::Value {
    json!({ "id": id, "room": room, "body": "hey", "at": 1,
            "author": { "id": author, "name": "bo", "display_name": "Bo" } })
}

#[test]
fn chosen_people_toast_and_the_menu_adds_more() {
    let mut fake = Fake::new("message-notifier").setting("users", json!("5")).start();
    fake.event("message_create", Some("discord:@me:3"), Some("9"), false, message("m1", "discord:@me:3", "9"));
    assert!(!fake.slots.contains_key("toast"));
    fake.event("message_create", Some("discord:@me:3"), Some("5"), false, message("m2", "discord:@me:3", "5"));
    assert!(words(&fake.slots["toast"]).contains("Bo sent a message"));
    assert!(fake.slots["toast"].to_string().contains("Click to jump to their dms"), "{}", fake.slots["toast"]);
    assert_eq!(fake.storage["watched"]["people"][0]["id"], "5", "typed ids moved into the list");
    fake.menu("watch", "9");
    assert!(fake.storage["watched"]["people"].as_array().unwrap().iter().any(|p| p["id"] == "9"));
    fake.event("message_create", Some("discord:@me:3"), Some("9"), false, message("m3", "discord:@me:3", "9"));
    assert!(fake.slots["toast"].to_string().contains("open.2"));
    fake.click("toast", "open.2", "");
    assert_eq!(fake.last("messages.jump_to")["message"], "m3");
    fake.menu("watch", "9");
    assert!(!fake.storage["watched"]["people"].as_array().unwrap().iter().any(|p| p["id"] == "9"));
    let page = words(&fake.slots["settings.page"]);
    assert!(page.contains("Users"), "{page}");
    fake.keep_drawings("message-notifier-page");
    fake.assert_clean();
}

#[test]
fn toasts_for_the_screenshot() {
    let mut fake = Fake::new("message-notifier")
        .setting("users", json!("5, 6"))
        .answer("servers.list", |_| ports_harness::ok(json!([{ "id": "5", "name": "Lantern", "muted": false }])))
        .answer("rooms.get", |_| ports_harness::ok(json!({ "id": "discord:5:77", "name": "general", "network": "discord" })))
        .start();
    let mut first = message("m1", "discord:5:77", "5");
    first["author"]["display_name"] = json!("Marcus");
    first["body"] = json!("pushed the fix for the login loop, can someone test it on Windows before I tag the release tonight?");
    fake.event("message_create", Some("discord:5:77"), Some("5"), false, first);
    fake.event("message_create", Some("discord:@me:3"), Some("6"), false, message("m2", "discord:@me:3", "6"));
    assert_eq!(fake.slots["toast"]["rows"].as_array().unwrap().len(), 3, "a row each with a divider between");
    assert!(fake.slots["toast"].to_string().contains("Click to jump to Lantern \u{203a} #general"), "{}", fake.slots["toast"]);
    fake.keep_drawings("message-notifier");
    fake.assert_clean();
}

#[test]
fn people_picked_from_menus_before_move_into_the_list() {
    let mut fake = Fake::new("message-notifier").stored("picked", json!(["7"])).start();
    assert_eq!(fake.storage["watched"]["people"][0]["id"], "7");
    assert!(fake.storage.get("picked").is_none());
    fake.event("message_create", Some("discord:@me:3"), Some("7"), false, message("m1", "discord:@me:3", "7"));
    assert!(words(&fake.slots["toast"]).contains("Bo sent a message"));
}
