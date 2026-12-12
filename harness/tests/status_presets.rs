//! Status Presets in the helper: presets from settings and from commands set
//! the custom status, with the emoji and the time it clears after.
use ports_harness::{Fake, words};
use serde_json::json;

#[test]
fn presets_are_set_saved_and_deleted() {
    let mut fake = Fake::new("status-presets")
        .setting("presets", json!([{ "name": "Lunch", "text": "eating", "emoji": "🍜", "minutes": 30 }]))
        .start();
    assert!(words(&fake.slots["settings.page"]).contains("eating"));
    let said = fake.command("status", json!({ "name": "lunch" }));
    assert!(said["notice"]["text"].as_str().unwrap().contains("eating"));
    assert_eq!(fake.last("discord.set_custom_status"), json!({ "text": "eating", "emoji": "🍜", "clear_after": 1800 }));
    fake.command("status-save", json!({ "name": "Focus", "text": "heads down" }));
    fake.click("settings.page", "p0", "");
    assert_eq!(fake.last("discord.set_custom_status")["text"], "heads down", "Focus sorts before Lunch");
    assert!(fake.command("status-list", json!({}))["notice"]["text"].as_str().unwrap().contains("`Focus`"));
    fake.command("status-delete", json!({ "name": "focus" }));
    assert!(fake.command("status", json!({ "name": "focus" }))["failed"]["message"].is_string());
    fake.command("status-clear", json!({}));
    assert_eq!(fake.last("discord.set_custom_status"), json!({ "text": "" }));
    fake.keep_drawings("status-presets");
    fake.assert_clean();
}

#[test]
fn custom_status_presets_choices() {
    let mut fake = Fake::new("status-presets")
        .setting("presets", json!([
            { "name": "Gym", "text": "lifting", "emoji": "", "clear": "60", "minutes": 0, "status": "dnd", "on": true },
            { "name": "Old", "text": "hidden", "emoji": "", "clear": "minutes", "minutes": 0, "status": "keep", "on": false }
        ]))
        .start();
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("lifting") && page.contains("clears after 1 hour") && page.contains("Do Not Disturb") && !page.contains("hidden"), "{page}");
    fake.click("settings.page", "p0", "");
    assert_eq!(fake.last("discord.set_custom_status"), json!({ "text": "lifting", "clear_after": 3600 }));
    assert_eq!(fake.last("discord.set_status"), json!({ "status": "dnd" }));
    assert!(fake.command("status", json!({ "name": "old" }))["failed"]["message"].as_str().unwrap().contains("turned off"));
    fake.assert_clean();
}
