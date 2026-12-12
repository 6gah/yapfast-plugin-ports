//! RPCEditor in the helper: rules edit what is published, the rest goes as it was.
use ports_harness::{Fake, words};
use serde_json::json;

fn game() -> serde_json::Value {
    json!({ "type": 0, "name": "Minecraft", "application_id": "111111111111111111", "details": "Survival",
            "state": "Day 3", "timestamps": { "start": 5 }, "assets": { "large_image": "mc", "large_text": "Blocks" } })
}

fn rule(extra: serde_json::Value) -> serde_json::Value {
    let mut base = json!({ "on": true, "app": "111111111111111111", "kind": "keep", "stream_url": "", "name": "", "details": "",
        "state": "", "large_text": "", "large_image": "", "small_text": "", "small_image": "",
        "hide_assets": false, "hide_timestamps": false, "hide": false });
    for (key, value) in extra.as_object().unwrap() {
        base[key] = value.clone();
    }
    base
}

#[test]
fn starts_with_no_settings_and_changes_nothing() {
    let mut fake = Fake::new("rpc-editor").start();
    let out = fake.activity_pre_publish(json!([game()]));
    assert!(out.get("changed").is_none() && out.get("block").is_none(), "{out}");
    fake.assert_clean();
}

#[test]
fn a_rule_edits_the_game_and_keeps_the_custom_status() {
    let custom = json!({ "type": 4, "name": "Custom Status", "state": "busy" });
    let mut fake = Fake::new("rpc-editor")
        .stored("rules", json!([rule(json!({ "kind": "listening", "name": "Music for :name:", "state": "null", "large_image": "https://x/y.png", "hide_timestamps": true }))]))
        .start();
    let out = fake.activity_pre_publish(json!([game(), custom.clone()]));
    let list = out["changed"]["activity"].as_array().unwrap_or_else(|| panic!("{out}"));
    assert_eq!(list.len(), 2);
    assert_eq!((list[0]["type"].as_u64(), list[0]["name"].as_str()), (Some(2), Some("Music for Minecraft")));
    assert!(list[0].get("state").is_none() && list[0].get("timestamps").is_none());
    assert_eq!(list[0]["assets"]["large_image"], "https://x/y.png");
    assert_eq!(list[0]["details"], "Survival");
    assert_eq!(list[1], custom);
    fake.assert_clean();
}

#[test]
fn off_switches_hide_and_other_apps() {
    let spotify = json!({ "type": 2, "name": "Spotify" });
    let mut fake = Fake::new("rpc-editor")
        .stored("rules", json!([rule(json!({ "hide": true }))]))
        .start();
    let out = fake.activity_pre_publish(json!([game(), spotify.clone()]));
    assert_eq!(out["changed"]["activity"], json!([spotify]), "the game is left out, the other kept");
    let mut off = Fake::new("rpc-editor")
        .setting("on", json!(false))
        .stored("rules", json!([rule(json!({ "hide": true }))]))
        .start();
    let out = off.activity_pre_publish(json!([game()]));
    assert!(out.get("changed").is_none(), "{out}");
    let mut other = Fake::new("rpc-editor").stored("rules", json!([rule(json!({ "app": "999", "hide": true }))])).start();
    assert!(other.activity_pre_publish(json!([game()])).get("changed").is_none());
    let mut disabled = Fake::new("rpc-editor").stored("rules", json!([rule(json!({ "on": false, "hide": true }))])).start();
    assert!(disabled.activity_pre_publish(json!([game()])).get("changed").is_none());
}

#[test]
fn running_apps_are_listed_on_the_page() {
    let mut fake = Fake::new("rpc-editor").start();
    assert!(words(&fake.slots["settings.page"]).contains("None seen yet"));
    fake.activity_pre_publish(json!([game()]));
    // The hook only notes the app; the timer stores it and redraws.
    assert!(fake.storage.get("seen").is_none());
    fake.tick("seen");
    let page = words(&fake.slots["settings.page"]);
    assert!(page.contains("Minecraft (111111111111111111)"), "{page}");
    assert_eq!(fake.storage["seen"][0][0], "Minecraft");
    assert!(page.contains("responsibility"));
    fake.assert_clean();
}

#[test]
fn the_page_adds_and_edits_a_rule_that_then_applies() {
    let mut fake = Fake::new("rpc-editor").start();
    fake.activity_pre_publish(json!([game()]));
    fake.tick("seen");
    fake.click("settings.page", "rule.new", "");
    let page = words(&fake.slots["settings.page"]);
    assert!(page.contains("Application 1") && page.contains("Pick a running app"), "{page}");
    fake.set_widget("settings.page", "rule.0.pick", "Minecraft (111111111111111111)", "");
    fake.set_widget("settings.page", "rule.0.kind", "Watching", "");
    fake.set_widget("settings.page", "rule.0.details", "so :details:", "");
    fake.set_widget("settings.page", "rule.0.hide_timestamps", "true", "");
    assert_eq!(fake.storage["rules"][0]["app"], "111111111111111111");
    let out = fake.activity_pre_publish(json!([game()]));
    let edited = &out["changed"]["activity"][0];
    assert_eq!((edited["type"].as_u64(), edited["details"].as_str()), (Some(3), Some("so Survival")), "{out}");
    assert!(edited.get("timestamps").is_none());
    fake.keep_drawings("rpc-editor");
    fake.click("settings.page", "rule.0.close", "");
    let closed = fake.slots["settings.page"].to_string();
    assert!(closed.contains("Watching") && closed.contains("111111111111111111"), "{closed}");
    fake.click("settings.page", "rule.0.open", "");
    fake.click("settings.page", "rule.0.delete", "");
    assert!(fake.activity_pre_publish(json!([game()])).get("changed").is_none(), "no rules, no change");
    fake.assert_clean();
}
