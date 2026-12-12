//! Custom RPC in the helper: the activity is set from the settings, follows
//! a settings change, and /rpc turns it off and on.
use ports_harness::{Fake, ok};
use serde_json::json;

#[test]
fn the_activity_follows_the_settings() {
    let mut fake = Fake::new("custom-rpc")
        .setting("name", json!("Roblox Studio"))
        .setting("details", json!("Building Launch a Pet"))
        .setting("timer", json!("since_start"))
        .setting("button1", json!("Play"))
        .setting("url1", json!("https://roblox.com"))
        .start();
    fake.event("account_ready", None, None, true, json!({}));
    let set = fake.finish("activity.set", ok(json!(true)));
    assert_eq!(set["name"], "Roblox Studio");
    assert_eq!(set["details"], "Building Launch a Pet");
    assert_eq!(set["start_ms"], 1_767_225_600_000u64);
    assert_eq!(set["buttons"], json!([{ "label": "Play", "url": "https://roblox.com" }]));
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("Discord Developer Portal"));
    for words in ["Preview", "Playing Roblox Studio", "Activity", "Images", "Buttons", "Time", "settings_form"] {
        assert!(page.contains(words), "{words}: {page}");
    }
    fake.keep_drawings("custom-rpc");
    fake.change(json!({ "state": "Pet pipeline" }));
    assert_eq!(fake.finish("activity.set", ok(json!(true)))["state"], "Pet pipeline");
    assert_eq!(fake.command("rpc", json!({ "on": false }))["notice"]["text"], "Your custom activity is hidden until /rpc on");
    assert_eq!(fake.waiting("activity.clear").len(), 1);
    fake.command("rpc", json!({ "on": true }));
    assert_eq!(fake.waiting("activity.set").len(), 1);
    fake.assert_clean();
}

#[test]
fn streaming_and_a_party() {
    let mut fake = Fake::new("custom-rpc")
        .setting("kind", json!("streaming"))
        .setting("stream_url", json!("https://twitch.tv/someone"))
        .setting("party_size", json!(2))
        .setting("party_max", json!(4))
        .start();
    let set = fake.finish("activity.set", ok(json!(true)));
    assert_eq!(set["kind"], "streaming");
    assert_eq!(set["url"], "https://twitch.tv/someone");
    assert_eq!(set["party"], json!({ "size": [2, 4] }));
}

#[test]
fn the_time_of_day_mode() {
    let mut fake = Fake::new("custom-rpc").setting("name", json!("Clock")).setting("timer", json!("time")).start();
    let set = fake.finish("activity.set", ok(json!(true)));
    let start = set["start_ms"].as_u64().unwrap();
    let now = 1_767_225_600_000i64;
    let local = now + ports_harness::local_offset_minutes() * 60_000;
    assert_eq!(start as i64, now - local.rem_euclid(86_400_000), "today's midnight on this clock");
}

#[test]
fn vencords_profiles() {
    let mut fake = Fake::new("custom-rpc").setting("name", json!("Factorio")).setting("details", json!("Belts")).start();
    fake.finish("activity.set", ok(json!(true)));
    // The settings became the "Default" profile, named after the application.
    assert_eq!(fake.storage["profiles"][0]["label"], "Factorio");
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("Select a profile") && page.contains("Add profile") && page.contains("Delete profile"), "{page}");
    fake.set_widget("settings.page", "profile.pick", "Add profile", "");
    assert_eq!(fake.storage["profiles"].as_array().unwrap().len(), 2);
    let sets = fake.called_with("settings.set");
    assert!(sets.contains(&json!({ "key": "name", "value": "Yapfast" })) && sets.contains(&json!({ "key": "details", "value": "" })), "a new profile starts at the defaults: {sets:?}");
    fake.set_widget("settings.page", "profile.name", "Minecraft", "");
    assert_eq!(fake.storage["profiles"][1]["label"], "Minecraft");
    fake.set_widget("settings.page", "profile.pick", "Factorio", "");
    assert!(fake.called_with("settings.set").iter().any(|c| *c == json!({ "key": "details", "value": "Belts" })), "the first profile's fields come back");
    fake.click("settings.page", "profile.delete", "");
    assert!(fake.slots["dialog"].to_string().contains("Delete \\\"Factorio\\\"?"), "{}", fake.slots["dialog"]);
    fake.click("dialog", "profile.confirm", "");
    assert_eq!(fake.storage["profiles"].as_array().unwrap().len(), 1);
    assert_eq!(fake.storage["profiles"][0]["label"], "Minecraft");
    fake.keep_drawings("custom-rpc-profiles");
}
