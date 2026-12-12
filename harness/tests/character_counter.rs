//! Character Counter in the helper: the count beside the composer or in a
//! banner, its levels, and what each setting changes.
use ports_harness::{Fake, ok, tree_fits, words};
use serde_json::json;

const ROOM: &str = "discord:1:2";

fn typed(fake: &mut Fake, text: &str) {
    fake.event("composer_change", Some(ROOM), None, true, json!({ "room": ROOM, "text": text }));
}

fn selected(fake: &mut Fake) {
    fake.event("room_selected", Some(ROOM), None, false, json!({}));
}

fn counter(fake: &Fake) -> String {
    words(&fake.slots["composer"])
}

#[test]
fn starts_quiet_and_counts_what_is_typed() {
    let mut fake = Fake::new("character-counter").start();
    assert!(!fake.slots.contains_key("composer") && !fake.slots.contains_key("banner"));
    assert!(fake.slots.contains_key("settings.page"));
    selected(&mut fake);
    typed(&mut fake, "hello");
    assert!(counter(&fake).contains("5/2000"), "{}", counter(&fake));
    assert!(tree_fits(&fake.slots["composer"]).is_ok());
    typed(&mut fake, "");
    assert!(!fake.slots.contains_key("composer"), "an empty box shows no counter");
    fake.assert_clean();
}

#[test]
fn colours_follow_the_levels() {
    let mut fake = Fake::new("character-counter").start();
    selected(&mut fake);
    typed(&mut fake, &"a".repeat(100));
    let muted = fake.slots["composer"].to_string();
    assert!(!muted.contains("text-case") && !muted.contains("\"level\"") && !muted.contains("\"tone\""), "the count alone at the muted level: {muted}");
    assert!(muted.contains("100/2000"), "{muted}");
    typed(&mut fake, &"a".repeat(1100));
    let warn = fake.slots["composer"].to_string();
    assert!(warn.contains("\"tone\":\"warning\"") && warn.contains("text-case") && warn.contains("\"selected\":true"), "{warn}");
    fake.keep_drawings("character-counter");
    typed(&mut fake, &"a".repeat(1900));
    let danger = fake.slots["composer"].to_string();
    assert!(danger.contains("\"tone\":\"danger\"") && danger.contains("\"selected\":true"), "{danger}");
    typed(&mut fake, &"a".repeat(2100));
    let over = fake.slots["composer"].to_string();
    assert!(over.contains("\"tone\":\"danger\"") && over.contains("2100/2000"), "{over}");
}

#[test]
fn colour_settings() {
    let mut fake = Fake::new("character-counter")
        .setting("warn_at", json!(10))
        .setting("danger_at", json!(20))
        .start();
    selected(&mut fake);
    typed(&mut fake, &"a".repeat(250));
    assert!(fake.slots["composer"].to_string().contains("\"tone\":\"warning\""));
    typed(&mut fake, &"a".repeat(500));
    assert!(fake.slots["composer"].to_string().contains("\"tone\":\"danger\""));
    let mut off = Fake::new("character-counter").setting("colour_effects", json!(false)).start();
    selected(&mut off);
    typed(&mut off, &"a".repeat(1990));
    let tree = off.slots["composer"].to_string();
    assert!(!tree.contains("danger") && !tree.contains("warning") && !tree.contains("text-case"), "{tree}");
    assert!(tree.contains("1990/2000"));
}

#[test]
fn limit_format_and_threshold_settings() {
    let mut nitro = Fake::new("character-counter").setting("plan", json!("nitro")).start();
    selected(&mut nitro);
    typed(&mut nitro, "abc");
    assert!(counter(&nitro).contains("3/4000"));
    let mut own = Fake::new("character-counter").setting("plan", json!("custom")).setting("custom_limit", json!(280)).start();
    selected(&mut own);
    typed(&mut own, "abc");
    assert!(counter(&own).contains("3/280"));
    let mut left = Fake::new("character-counter").setting("format", json!("left")).start();
    selected(&mut left);
    typed(&mut left, "abc");
    assert!(counter(&left).contains("1997 left"));
    let mut after = Fake::new("character-counter").setting("show_after", json!(50)).start();
    selected(&mut after);
    typed(&mut after, "abc");
    assert!(!after.slots.contains_key("composer"), "below the level nothing shows");
    typed(&mut after, &"a".repeat(1200));
    assert!(counter(&after).contains("1200/2000"));
    let mut spaces = Fake::new("character-counter").setting("count_spaces", json!(false)).start();
    selected(&mut spaces);
    typed(&mut spaces, "a b c");
    assert!(counter(&spaces).contains("3/2000"));
    let mut empty = Fake::new("character-counter").setting("show_empty", json!(true)).start();
    selected(&mut empty);
    typed(&mut empty, "");
    assert!(counter(&empty).contains("0/2000"));
}

#[test]
fn a_banner_when_asked_and_a_setting_change_moves_it() {
    // A setting change recounts the draft: the host answers with what is typed.
    let mut fake = Fake::new("character-counter")
        .setting("where", json!("banner"))
        .answer("composer.get_draft", |_| ports_harness::ok(json!({ "body": "hello" })))
        .start();
    selected(&mut fake);
    typed(&mut fake, "hello");
    assert!(!fake.slots.contains_key("composer"));
    let banner = words(&fake.slots["banner"]);
    assert!(banner.contains("5/2000") && banner.contains("1995 left"), "{banner}");
    assert!(tree_fits(&fake.slots["banner"]).is_ok());
    fake.change(json!({ "where": "composer" }));
    assert!(!fake.slots.contains_key("banner") && fake.slots.contains_key("composer"));
}

#[test]
fn another_room_keeps_its_own_count_and_an_unsent_draft_counts() {
    let mut fake = Fake::new("character-counter")
        .answer("composer.get_draft", |payload| match payload["room"].as_str() {
            Some("discord:3:4") => ok(json!({ "body": "left for later", "caret": 3, "selection": null })),
            _ => ok(json!({ "body": "", "caret": 0, "selection": null })),
        })
        .start();
    selected(&mut fake);
    typed(&mut fake, "hello");
    // Typing in a room that isn't open doesn't draw.
    fake.event("composer_change", Some("discord:9:9"), None, true, json!({ "room": "discord:9:9", "text": "zzzzzzzz" }));
    assert!(counter(&fake).contains("5/2000"));
    fake.event("room_selected", Some("discord:3:4"), None, false, json!({}));
    assert!(counter(&fake).contains("14/2000"), "{}", counter(&fake));
    assert_eq!(fake.last("composer.get_draft"), json!({ "room": "discord:3:4", "detail": true }));
}

#[test]
fn the_selection_counts_when_asked() {
    let mut fake = Fake::new("character-counter")
        .setting("show_selected", json!(true))
        .answer("composer.get_draft", |_| ok(json!({ "body": "hello world", "caret": 5, "selection": [0, 5] })))
        .start();
    selected(&mut fake);
    typed(&mut fake, "hello world");
    assert!(counter(&fake).contains("5/11/2000"), "{}", counter(&fake));
    let mut plain = Fake::new("character-counter")
        .answer("composer.get_draft", |_| ok(json!({ "body": "hello world", "caret": 5, "selection": [0, 5] })))
        .start();
    selected(&mut plain);
    typed(&mut plain, "hello world");
    assert!(counter(&plain).contains("11/2000") && !counter(&plain).contains("5/11"));
}

#[test]
fn clicking_the_count_says_what_it_comes_to_and_a_failed_read_is_quiet() {
    let mut fake = Fake::new("character-counter")
        .answer("composer.get_draft", |_| json!({ "error": "gone" }))
        .start();
    selected(&mut fake);
    typed(&mut fake, &"a".repeat(2500));
    fake.click("composer", "count", ROOM);
    assert_eq!(fake.toasts.len(), 1);
    assert!(fake.toasts[0].contains("2500 of 2000") && fake.toasts[0].contains("2 messages"), "{:?}", fake.toasts);
    assert!(counter(&fake).contains("2500/2000"), "a failed read leaves the count");
    fake.assert_clean();
}
