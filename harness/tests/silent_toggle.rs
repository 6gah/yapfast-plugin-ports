//! Silent Message Toggle in the helper: the switch draws, a click turns it on,
//! the next send goes as @silent and the switch turns itself off.
use ports_harness::{Fake, words};
use serde_json::json;

#[test]
fn a_click_makes_the_next_message_silent_once() {
    let mut fake = Fake::new("silent-toggle").start();
    assert!(words(&fake.slots["composer"]).contains("Enable Silent Message"));
    let off = fake.slots["composer"].to_string();
    assert!(off.contains(r#""icon":"bell-off""#) && off.contains(r#""tone":"danger""#) && off.contains(r#""selected":true"#), "off is the struck bell: {off}");
    // The shot draws the struck bell, the state the original shows first.
    fake.keep_drawings("silent-toggle");
    assert_eq!(fake.send("discord:1:2", "hi"), json!("unchanged"));
    fake.click("composer", "toggle", "discord:1:2");
    assert!(words(&fake.slots["composer"]).contains("Disable Silent Message"));
    assert_eq!(fake.storage["on"], json!(true));
    let on = fake.slots["composer"].to_string();
    assert!(on.contains(r#""icon":"bell""#) && !on.contains("selected") && !on.contains("bell-off"), "the plain bell: {on}");
    assert_eq!(fake.send("discord:1:2", "hi")["changed"]["draft"]["body"], "@silent hi");
    assert_eq!(fake.send("discord:1:2", "again"), json!("unchanged"), "it turned itself off");
    assert!(fake.slots["composer"].to_string().contains("selected"), "off is the struck bell in the danger ink (selected applies the tone)");
    fake.assert_clean();
}

#[test]
fn it_can_stay_on_and_follow_a_keybind_per_conversation() {
    let mut fake = Fake::new("silent-toggle")
        .setting("after_send", json!("stay"))
        .setting("per_channel", json!(true))
        .start();
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({ "id": "discord:1:2", "name": "general" }));
    fake.input(json!({ "kind": "keybind", "action": "toggle" }));
    assert_eq!(fake.send("discord:1:2", "a")["changed"]["draft"]["body"], "@silent a");
    assert_eq!(fake.send("discord:1:2", "b")["changed"]["draft"]["body"], "@silent b");
    assert_eq!(fake.send("discord:1:3", "c"), json!("unchanged"), "another conversation");
    assert_eq!(fake.send("discord:1:2", "@silent d"), json!("unchanged"), "already silent");
    fake.assert_clean();
}

#[test]
fn the_switch_resets_on_a_new_channel_unless_kept() {
    let mut fake = Fake::new("silent-toggle").setting("auto_disable", json!(false)).start();
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({ "id": "discord:1:2", "name": "general" }));
    fake.click("composer", "toggle", "discord:1:2");
    fake.event("room_selected", Some("discord:1:3"), None, true, json!({ "id": "discord:1:3", "name": "memes" }));
    assert_eq!(fake.send("discord:1:3", "a"), json!("unchanged"), "Don't persist: off in the new channel");
    fake.change(json!({ "persist": "channels" }));
    fake.click("composer", "toggle", "discord:1:3");
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({ "id": "discord:1:2", "name": "general" }));
    assert_eq!(fake.send("discord:1:2", "b")["changed"]["draft"]["body"], "@silent b");
    fake.assert_clean();
}

#[test]
fn only_restarts_mode_brings_the_switch_back_after_a_restart() {
    let fake = Fake::new("silent-toggle").stored("on", json!(true)).start();
    assert!(words(&fake.slots["composer"]).contains("Enable Silent Message"));
    let fake = Fake::new("silent-toggle").stored("on", json!(true)).setting("persist", json!("restarts")).start();
    assert!(words(&fake.slots["composer"]).contains("Disable Silent Message"));
}

#[test]
fn the_settings_page_is_in_sections() {
    let fake = ports_harness::Fake::new("silent-toggle").start();
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("settings_form") && page.contains("\"The switch\""), "{page}");
    fake.keep_drawings("silent-toggle-settings");
}
