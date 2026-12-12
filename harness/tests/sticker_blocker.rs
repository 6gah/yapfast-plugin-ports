//! Sticker Blocker in the helper: stickers, people and servers hidden from
//! their menus and the page's pickers, and a row carrying a hidden sticker
//! has its media hidden, with a card saying so and Unblock and Show once.
use ports_harness::{Fake, ok, words};
use serde_json::json;

const WAVE: &str = "900000000000000001";
const HEART: &str = "900000000000000002";

#[test]
fn menus_and_the_page_keep_the_lists() {
    let mut fake = Fake::new("sticker-blocker")
        .answer("servers.list", |_| ok(json!([{ "id": "500000000000000005", "name": "Cats", "muted": false, "muted_channels": [] }])))
        .answer("servers.details", |_| ok(json!({ "roles": [], "emojis": [], "stickers": [
            { "id": WAVE, "name": "wave", "format": 1, "url": "https://media.discordapp.net/stickers/1.png" },
            { "id": HEART, "name": "heart", "format": 1, "url": "https://media.discordapp.net/stickers/2.png" } ] })))
        .answer("people.friends", |_| ok(json!([{ "id": "420000000000000042", "name": "Ada", "avatar": "" }])))
        .answer("people.blocked", |_| ok(json!([])))
        .start();

    // A message tells it the sticker's name; the sticker's menu blocks it.
    fake.event("message_create", Some("discord:500000000000000005:6"), Some("7"), false, json!({
        "id": "d:1", "room": "discord:500000000000000005:6", "body": "", "at": 1,
        "author": { "id": "700000000000000007", "name": "bob" },
        "stickers": [{ "id": WAVE, "name": "wave" }] }));
    fake.menu("sticker", WAVE);
    assert!(fake.toasts.iter().any(|t| t == "wave is hidden now"), "{:?}", fake.toasts);
    assert_eq!(fake.storage["lists"]["blocked"][0], json!({ "id": WAVE, "name": "wave" }));
    assert!(!fake.called_with("ui.redecorate").is_empty());
    // A row without stickers is left alone; one carrying the blocked
    // sticker has its media hidden, with a card.
    assert!(fake.decorate("discord:500000000000000005:6", "d:2", "7", "hi", false).is_null());
    let row = fake.decorate_row("discord:500000000000000005:6", "d:3", "700000000000000007", "", false, true, &[WAVE]);
    assert_eq!(row["hide_media"], true, "{row}");
    let card = words(&row["tree"]);
    assert!(card.contains("Unblock wave") && card.contains("Show once"), "{card}");
    assert!(row["tree"].to_string().contains("asset:assets/blocked.png"));
    assert!(fake.decorate_row("discord:500000000000000005:6", "d:4", "7", "", false, false, &[HEART]).is_null(), "not blocked");
    fake.click("message", "show", "d:3");
    assert!(fake.decorate_row("discord:500000000000000005:6", "d:3", "7", "", false, false, &[WAVE]).is_null(), "shown once");
    // Every sticker, as a setting, from the page's form; a sticker whose
    // name isn't known yet is "this sticker", then its name once seen.
    fake.change(json!({ "block_all": true }));
    let all = fake.decorate_row("discord:500000000000000005:6", "d:5", "7", "", false, false, &[HEART]);
    assert!(words(&all["tree"]).contains("Always show this sticker"), "{all}");
    fake.event("message_create", Some("discord:500000000000000005:6"), Some("7"), false, json!({
        "id": "d:7", "room": "discord:500000000000000005:6", "body": "", "at": 2,
        "author": { "id": "700000000000000007", "name": "bob" },
        "stickers": [{ "id": HEART, "name": "heart" }] }));
    let all = fake.decorate_row("discord:500000000000000005:6", "d:5", "7", "", false, false, &[HEART]);
    assert!(words(&all["tree"]).contains("Always show heart"), "{all}");
    fake.change(json!({ "block_all": false }));
    // The blocked one again, with the original's red Unblock <name>.
    let blocked = fake.decorate_row("discord:500000000000000005:6", "d:10", "700000000000000007", "", false, false, &[WAVE]);
    assert!(words(&blocked["tree"]).contains("Unblock wave"), "{blocked}");

    // The page lists it, and its pickers add from the server's stickers,
    // friends and servers.
    fake.input(json!({ "kind": "widget", "slot": "settings.page", "id": "#opened", "value": "", "subject": "" }));
    let page = words(&fake.slots["settings.page"]);
    assert!(page.contains("wave") && page.contains("Cats") && page.contains("Ada"), "{page}");
    let forms: Vec<&serde_json::Value> = fake.slots["settings.page"]["rows"].as_array().unwrap().iter()
        .filter(|row| row["cells"][0]["kind"] == "settings_form").collect();
    assert_eq!(forms.len(), 2, "the switches are the settings' own form, at the page's top level");
    fake.set_widget("settings.page", "pick.allowed.sticker", "heart", "");
    fake.click("settings.page", "add.allowed", "");
    assert_eq!(fake.storage["lists"]["allowed"][0]["name"], "heart");
    fake.click("settings.page", "add.people", "");
    assert_eq!(fake.storage["lists"]["people"][0], json!({ "id": "420000000000000042", "name": "Ada" }));
    fake.click("settings.page", "add.servers", "");
    assert_eq!(fake.storage["lists"]["servers"][0], json!({ "id": "500000000000000005", "name": "Cats" }));
    fake.click("settings.page", "remove.blocked.0", "");
    assert_eq!(fake.storage["lists"]["blocked"], json!([]));
    fake.keep_drawings("sticker-blocker");

    // A person's and a server's menus flip them.
    fake.menu("server", "500000000000000005");
    assert!(fake.toasts.iter().any(|t| t == "Stickers in Cats show again"), "{:?}", fake.toasts);
    fake.menu("person", "discord:700000000000000007");
    assert!(fake.toasts.iter().any(|t| t == "bob's stickers are hidden now"), "{:?}", fake.toasts);
    fake.assert_clean();
}
