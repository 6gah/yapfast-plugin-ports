//! Relationship Notifier in the helper: a friend going is told and logged.
use ports_harness::{Fake, ok, words};
use serde_json::json;

#[test]
fn a_removed_friend_is_told_and_logged() {
    let mut fake = Fake::new("relationship-notifier")
        .answer("people.get", |_| ok(json!({ "id": "5", "name": "cy" })))
        .start();
    fake.event("relationship_remove", None, None, false, json!({ "person": "5", "was": "friend" }));
    assert_eq!(fake.last("notify.send")["text"], "cy removed you as a friend.");
    fake.event("relationship_add", None, None, false, json!({ "person": "5" }));
    assert_eq!(fake.called_with("notify.send").len(), 1, "additions are off by default");
    assert!(words(&fake.slots["toast"]).contains("cy removed you as a friend."));
    fake.click("toast", "profile", "");
    assert_eq!(fake.last("ui.open_profile")["person"], "5");
    fake.command("relationships", json!({}));
    assert!(words(&fake.slots["dialog"]).contains("cy removed you as a friend."));
    let dialog = fake.slots["dialog"].to_string();
    assert!(dialog.contains("\"kind\":\"item\"") && dialog.contains("\"width\":32"), "each change a row with its picture's box and time: {dialog}");
    assert!(fake.slots["toast"].to_string().contains("\"width\":40"), "{}", fake.slots["toast"]);
    fake.keep_drawings("relationship-notifier");
    fake.assert_clean();
}

#[test]
fn leaving_a_server_or_a_group_is_told() {
    let mut fake = Fake::new("relationship-notifier").start();
    fake.event("server_remove", None, None, false, json!({ "server": "9", "name": "Lantern" }));
    assert_eq!(fake.last("notify.send")["text"], "You were removed from the server Lantern.");
    fake.event("group_dm_remove", None, None, false, json!({ "room": "discord:@me:4", "name": "trip crew" }));
    assert_eq!(fake.last("notify.send")["text"], "You were removed from the group trip crew.");
    fake.event("relationship_remove", None, None, false, json!({ "person": "5", "name": "cy", "was": "friend" }));
    assert_eq!(fake.last("notify.send")["text"], "cy removed you as a friend.");
    assert!(fake.called_with("people.get").is_empty(), "the name came with the event");
}

#[test]
fn offline_removals_are_told_at_start() {
    let mut fake = Fake::new("relationship-notifier")
        .stored("snapshot", json!({ "friends": { "1": { "name": "ada" }, "2": { "name": "bo" } }, "servers": { "10": { "name": "Fox Den" }, "11": { "name": "Old" } } }))
        .answer("people.friends", |_| ok(json!([{ "id": "2", "name": "bo" }])))
        .answer("servers.list", |_| ok(json!([{ "id": "10", "name": "Fox Den", "muted": false }])))
        .start();
    assert!(fake.called_with("timers.after").iter().any(|timer| timer["tag"] == "offline"));
    fake.tick("offline");
    let told: Vec<String> = fake.called_with("notify.send").iter().map(|n| n["text"].as_str().unwrap_or_default().to_owned()).collect();
    assert_eq!(told, vec!["You are no longer friends with ada.", "You are no longer in the server Old."]);
    assert_eq!(fake.storage["snapshot"]["friends"], json!({ "2": { "name": "bo" } }));
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("offline_removals") && page.contains("Added"), "{page}");
    fake.keep_drawings("relationship-notifier-page");
    fake.assert_clean();
}

#[test]
fn offline_removals_off_tells_nothing() {
    let mut fake = Fake::new("relationship-notifier")
        .setting("offline_removals", json!(false))
        .stored("snapshot", json!({ "friends": { "1": { "name": "ada" } }, "servers": {} }))
        .answer("people.friends", |_| ok(json!([{ "id": "2", "name": "bo" }])))
        .answer("servers.list", |_| ok(json!([])))
        .start();
    fake.tick("offline");
    assert!(fake.called_with("notify.send").is_empty());
}
