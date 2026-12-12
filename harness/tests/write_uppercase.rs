//! Write Uppercase in the real helper: a sent draft comes out capitalised.
use ports_harness::{Fake, words};
use serde_json::json;

#[test]
fn a_draft_is_capitalised() {
    let mut fake = Fake::new("write-uppercase").start();
    let outcome = fake.send("discord:1:2", "hi there. ok then! see `a. b` now");
    assert_eq!(outcome["changed"]["draft"]["body"], "Hi there. ok then! See `a. b` now", "{outcome}");
    assert_eq!(fake.send("discord:1:2", "Already Fine."), json!("unchanged"));
    fake.assert_clean();
}

#[test]
fn settings_decide_what_is_left_alone() {
    let mut fake = Fake::new("write-uppercase")
        .setting("blocked", json!("hi"))
        .setting("lines", json!(true))
        .setting("edits", json!(false))
        .start();
    let outcome = fake.send("discord:1:2", "hi there. ok\nnext");
    assert_eq!(outcome["changed"]["draft"]["body"], "hi there. Ok\nNext", "{outcome}");
    let edit = fake.hook("message_pre_edit", json!({ "draft": { "room": "discord:1:2", "body": "x", "attachments": [] } }));
    assert_eq!(edit, json!("unchanged"));
}

#[test]
fn edits_by_default_and_the_quick_toggle_turns_it_off_here() {
    let mut fake = Fake::new("write-uppercase").start();
    let edit = fake.hook("message_pre_edit", json!({ "draft": { "room": "discord:1:2", "body": "x", "attachments": [] } }));
    assert_eq!(edit["changed"]["draft"]["body"], "X", "BetterDiscord edits too by default");
    assert!(!fake.slots.contains_key("composer"));
    fake.change(json!({ "quick_toggle": true }));
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({ "id": "discord:1:2", "name": "general" }));
    assert!(words(&fake.slots["composer"]).contains("Write Uppercase is on here"));
    let on = fake.slots["composer"].to_string();
    assert!(on.contains(r#""icon":"text-case""#) && on.contains(r#""selected":true"#), "on is an icon on the accent wash: {on}");
    fake.keep_drawings("write-uppercase");
    fake.click("composer", "toggle", "discord:1:2");
    assert_eq!(fake.send("discord:1:2", "hi"), json!("unchanged"), "off here");
    let off = fake.slots["composer"].to_string();
    assert!(off.contains(r#""icon":"text-case""#) && !off.contains("selected"), "off is the bare icon: {off}");
    assert_eq!(fake.send("discord:1:3", "hi")["changed"]["draft"]["body"], "Hi", "on elsewhere");
    fake.change(json!({ "normal": false }));
    assert_eq!(fake.send("discord:1:3", "hi"), json!("unchanged"));
    fake.assert_clean();
}

#[test]
fn the_settings_page_is_in_sections() {
    let fake = ports_harness::Fake::new("write-uppercase").start();
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("settings_form") && page.contains("\"Where\""), "{page}");
    fake.keep_drawings("write-uppercase-settings");
}
