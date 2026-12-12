//! Keyword Notify in the helper: matches toast, are logged, and respect the rules.
use ports_harness::{Fake, ok, words};
use serde_json::json;

fn message(id: &str, room: &str, body: &str, bot: bool) -> serde_json::Value {
    json!({ "id": id, "room": room, "body": body, "at": 1,
            "author": { "id": "7", "name": "ada", "display_name": "Ada", "bot": bot } })
}

#[test]
fn matches_toast_and_are_logged() {
    let mut fake = Fake::new("keyword-notify")
        .setting("keywords", json!([
            { "find": "pizza", "ignore_case": true, "bots": false, "only_in": "", "never_in": "", "priority": "blacklist" },
            { "find": "bu+g\\d", "ignore_case": false, "bots": true, "only_in": "", "never_in": "99", "priority": "blacklist" }
        ]))
        .start();
    fake.event("message_create", Some("discord:@me:3"), Some("7"), false, message("m1", "discord:@me:3", "who wants PIZZA", false));
    assert!(words(&fake.slots["toast"]).contains("Ada"));
    assert!(fake.slots["toast"].to_string().contains("who wants PIZZA"), "{}", fake.slots["toast"]);
    fake.event("message_create", Some("discord:@me:3"), Some("7"), false, message("m2", "discord:@me:3", "buuug3 found", true));
    assert!(!fake.slots["toast"].to_string().contains("open.2"), "bots are skipped for that keyword");
    fake.event("message_create", Some("discord:@me:3"), Some("7"), false, message("m3", "discord:@me:3", "buuug3 found", false));
    assert!(fake.slots["toast"].to_string().contains("open.2"));
    fake.event("message_create", Some("discord:@me:3"), Some("7"), true, { let mut own = message("m4", "discord:@me:3", "pizza", false); own["author"]["own"] = json!(true); own });
    assert_eq!(fake.storage["log"].as_array().unwrap().len(), 2);
    let log = fake.command("keyword-log", json!({}));
    assert!(log["notice"]["text"].as_str().unwrap().contains("buuug3"));
    assert_eq!(fake.storage["entries"][1]["blacklist"][0]["id"], "99", "the old rows' typed ids moved into the editor");
    fake.assert_clean();
}

#[test]
fn toasts_for_the_screenshot() {
    let mut fake = Fake::new("keyword-notify")
        .setting("keywords", json!([
            { "find": "release", "ignore_case": true, "bots": true, "only_in": "", "never_in": "", "priority": "blacklist" },
            { "find": "yapfast", "ignore_case": true, "bots": true, "only_in": "", "never_in": "", "priority": "blacklist" }
        ]))
        .answer("rooms.get", |_| ports_harness::ok(json!({ "id": "discord:5:77", "name": "announcements", "network": "discord" })))
        .start();
    let mut one = message("m1", "discord:5:77", "the release is out! grab it from the downloads page, and tell us in #feedback if anything breaks for you", false);
    one["author"]["display_name"] = json!("Priya");
    fake.event("message_create", Some("discord:5:77"), Some("7"), false, one);
    fake.event("message_create", Some("discord:@me:3"), Some("7"), false, message("m2", "discord:@me:3", "is Yapfast faster than the web app?", false));
    assert_eq!(fake.slots["toast"]["rows"].as_array().unwrap().len(), 3, "a row each with a divider between");
    assert!(words(&fake.slots["toast"]).contains("Priya (#announcements)"));
    fake.keep_drawings("keyword-notify");
    fake.assert_clean();
}

#[test]
fn the_editor_adds_an_entry_and_picks_its_lists_by_name() {
    let mut fake = Fake::new("keyword-notify")
        .answer("servers.list", |_| ok(json!([{ "id": "5", "name": "Lantern", "muted": false }])))
        .answer("rooms.list", |_| ok(json!([{ "id": "discord:5:77", "name": "general", "network": "discord", "server": "5" }])))
        .answer("people.friends", |_| ok(json!([{ "id": "7", "name": "ada", "display_name": "Ada" }])))
        .start();
    fake.click("settings.page", "#opened", "");
    assert!(words(&fake.slots["settings.page"]).contains("No keywords yet"));
    fake.click("settings.page", "kw.new", "");
    fake.set_widget("settings.page", "kw.0.find", "pizza", "");
    fake.set_widget("settings.page", "kw.0.white.pick", "#general \u{b7} Lantern", "");
    fake.click("settings.page", "kw.0.white.add", "");
    fake.set_widget("settings.page", "kw.0.black.pick", "Ada", "");
    fake.click("settings.page", "kw.0.black.add", "");
    let entry = &fake.storage["entries"][0];
    assert_eq!(entry["find"], "pizza");
    assert_eq!(entry["whitelist"][0]["id"], "77");
    assert_eq!(entry["blacklist"][0]["id"], "7");
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("Keyword Entry 1") && page.contains("List priority (Advanced)"), "{page}");
    fake.keep_drawings("keyword-notify-page");
    // Only #general counts, and Ada is on the blacklist.
    let mut bo = message("m1", "discord:5:77", "pizza time", false);
    bo["author"]["id"] = json!("8");
    fake.event("message_create", Some("discord:5:77"), Some("8"), false, bo);
    assert!(fake.slots.get("toast").is_some_and(|t| t.to_string().contains("pizza time")));
    fake.event("message_create", Some("discord:5:77"), Some("7"), false, message("m2", "discord:5:77", "pizza again", false));
    assert!(!fake.slots["toast"].to_string().contains("pizza again"), "Ada is blacklisted");
    fake.event("message_create", Some("discord:5:78"), Some("8"), false, { let mut m = message("m3", "discord:5:78", "pizza elsewhere", false); m["author"]["id"] = json!("8"); m });
    assert!(!fake.slots["toast"].to_string().contains("pizza elsewhere"), "not on the whitelist");
    fake.click("settings.page", "kw.0.delete", "");
    assert_eq!(fake.storage["entries"], json!([]));
    fake.assert_clean();
}
