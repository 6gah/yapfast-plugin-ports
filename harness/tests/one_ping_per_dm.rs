//! One Ping Per DM in the helper: the first message of a DM conversation pings, the rest stay quiet until it is
//! opened; every setting changes what is let through; the people list and the user menu row; start-up and errors.
use ports_harness::Fake;
use ports_harness::real::{ALICE, BOB, CHANNEL, DM_CHANNEL, GUILD};
use serde_json::{Value, json};

fn dm() -> String {
    format!("discord:@me:{DM_CHANNEL}")
}

fn group() -> String {
    "discord:@me:1300000000000000099".to_owned()
}

/// A message id made `minutes` after the first (a snowflake's time is its top bits).
fn msg(minutes: u64) -> String {
    format!("d:{}", (1_000_000_000u64 + minutes * 60_000) << 22)
}

fn kept_back(outcome: &Value) -> bool {
    outcome["changed"]["notification"]["show"] == json!(false)
}

fn dm_note(fake: &mut Fake, message: &str, extra: Value) -> Value {
    let mut subject = json!({ "room": dm(), "message": message, "author": ALICE, "author_name": "Ann", "title": "Ann", "direct": true });
    for (key, value) in extra.as_object().cloned().unwrap_or_default() {
        subject[key] = value;
    }
    fake.notification(subject)
}

fn group_note(fake: &mut Fake, message: &str, extra: Value) -> Value {
    let mut subject = json!({ "room": group(), "message": message, "author": ALICE, "author_name": "Ann", "title": "Ann in Study group", "direct": true });
    for (key, value) in extra.as_object().cloned().unwrap_or_default() {
        subject[key] = value;
    }
    fake.notification(subject)
}

#[test]
fn starts_with_no_settings_and_draws_its_page() {
    let fake = Fake::new("one-ping-per-dm").start();
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("Which DMs") && page.contains("Still ping for") && page.contains("Starting over") && page.contains("Always ping for"), "{page}");
    fake.assert_clean();
}

#[test]
fn only_the_first_message_of_a_dm_pings() {
    let mut fake = Fake::new("one-ping-per-dm").start();
    assert_eq!(dm_note(&mut fake, &msg(0), json!({})), json!("unchanged"), "the first message pings as Yapfast would");
    assert!(kept_back(&dm_note(&mut fake, &msg(1), json!({}))), "the second is kept back");
    assert!(kept_back(&dm_note(&mut fake, &msg(2), json!({ "author": BOB, "author_name": "Bob", "title": "Bob" }))), "whoever writes");
    assert_eq!(fake.storage["pinged"][dm()], json!(1_000_000_000u64 + 1_420_070_400_000u64), "the conversation is remembered");
    fake.assert_clean();
}

#[test]
fn other_conversations_servers_and_do_not_disturb_are_left_alone() {
    let mut fake = Fake::new("one-ping-per-dm").start();
    assert_eq!(dm_note(&mut fake, &msg(0), json!({})), json!("unchanged"));
    let other = format!("discord:@me:{}", "1300000000000000077");
    assert_eq!(dm_note(&mut fake, &msg(1), json!({ "room": other })), json!("unchanged"), "another DM pings once too");
    for n in 0..3 {
        let server = fake.notification(json!({ "room": format!("discord:{GUILD}:{CHANNEL}"), "message": msg(n), "direct": false }));
        assert_eq!(server, json!("unchanged"), "a server's message is never touched");
    }
    assert_eq!(dm_note(&mut fake, &msg(3), json!({ "room": "discord:@me:1300000000000000055", "show": false, "dnd": true })), json!("unchanged"), "a notification that wasn't to show doesn't count as a ping");
    assert_eq!(dm_note(&mut fake, &msg(4), json!({ "room": "discord:@me:1300000000000000055" })), json!("unchanged"), "so the next one still pings");
    fake.assert_clean();
}

#[test]
fn opening_the_conversation_resets_the_limit() {
    let mut fake = Fake::new("one-ping-per-dm").start();
    dm_note(&mut fake, &msg(0), json!({}));
    assert!(kept_back(&dm_note(&mut fake, &msg(1), json!({}))));
    fake.select_room(&dm());
    assert!(fake.storage.get("pinged").is_none_or(|p| p.get(dm()).is_none()), "forgotten");
    fake.select_room("discord:@me:1300000000000000088");
    assert_eq!(dm_note(&mut fake, &msg(2), json!({})), json!("unchanged"), "the next message pings again");
    assert!(kept_back(&dm_note(&mut fake, &msg(3), json!({}))));
}

#[test]
fn a_conversation_on_screen_is_read_as_it_comes() {
    let mut fake = Fake::new("one-ping-per-dm").start();
    fake.select_room(&dm());
    for n in 0..3 {
        assert_eq!(dm_note(&mut fake, &msg(n), json!({})), json!("unchanged"));
    }
    fake.select_room("discord:@me:1300000000000000088");
    assert_eq!(dm_note(&mut fake, &msg(5), json!({})), json!("unchanged"), "nothing was remembered while it was open");
}

#[test]
fn a_conversation_left_open_in_a_background_window_still_limits() {
    let mut fake = Fake::new("one-ping-per-dm").start();
    fake.select_room(&dm());
    fake.event("app_focus", None, None, false, json!({ "focused": false }));
    assert_eq!(dm_note(&mut fake, &msg(0), json!({})), json!("unchanged"), "the first pings");
    assert!(kept_back(&dm_note(&mut fake, &msg(1), json!({}))), "the open but unfocused DM is not read");
    assert!(fake.storage["pinged"].get(dm()).is_some());
    fake.event("app_focus", None, None, false, json!({ "focused": true }));
    assert!(fake.storage["pinged"].get(dm()).is_none(), "focus reads the open conversation");
    assert_eq!(dm_note(&mut fake, &msg(2), json!({})), json!("unchanged"), "focused: read as it comes");
    assert!(fake.storage["pinged"].get(dm()).is_none());
    fake.assert_clean();
}

#[test]
fn which_dms_are_affected() {
    let mut users = Fake::new("one-ping-per-dm").setting("channel_to_affect", json!("user_dm")).start();
    dm_note(&mut users, &msg(0), json!({}));
    assert!(kept_back(&dm_note(&mut users, &msg(1), json!({}))));
    group_note(&mut users, &msg(2), json!({}));
    assert_eq!(group_note(&mut users, &msg(3), json!({})), json!("unchanged"), "group DMs ping every time");

    let mut groups = Fake::new("one-ping-per-dm").setting("channel_to_affect", json!("group_dm")).start();
    dm_note(&mut groups, &msg(0), json!({}));
    assert_eq!(dm_note(&mut groups, &msg(1), json!({})), json!("unchanged"), "user DMs ping every time");
    group_note(&mut groups, &msg(2), json!({}));
    assert!(kept_back(&group_note(&mut groups, &msg(3), json!({}))));
}

#[test]
fn mentions_and_everyone_follow_their_settings() {
    let mut off = Fake::new("one-ping-per-dm").start();
    dm_note(&mut off, &msg(0), json!({}));
    assert!(kept_back(&dm_note(&mut off, &msg(1), json!({ "mention": true }))), "mentions are throttled by default, as the original");
    group_note(&mut off, &msg(2), json!({}));
    assert!(kept_back(&group_note(&mut off, &msg(3), json!({ "mention": true, "body": "@everyone hi" }))));

    let mut on = Fake::new("one-ping-per-dm").setting("allow_mentions", json!(true)).start();
    dm_note(&mut on, &msg(0), json!({}));
    assert!(kept_back(&dm_note(&mut on, &msg(1), json!({}))));
    assert_eq!(dm_note(&mut on, &msg(2), json!({ "mention": true })), json!("unchanged"), "a mention still pings");
    group_note(&mut on, &msg(3), json!({}));
    assert!(kept_back(&group_note(&mut on, &msg(4), json!({ "mention": true, "body": "@here now" }))), "@here is not a mention unless allowed");

    let mut every = Fake::new("one-ping-per-dm").setting("allow_everyone", json!(true)).start();
    group_note(&mut every, &msg(0), json!({}));
    assert_eq!(group_note(&mut every, &msg(1), json!({ "mention": true, "body": "@everyone hi" })), json!("unchanged"));
    assert!(kept_back(&group_note(&mut every, &msg(2), json!({ "mention": false, "body": "@everyone in words only" }))), "no mention, no ping");
}

#[test]
fn a_conversation_pings_again_after_the_time_given() {
    let mut fake = Fake::new("one-ping-per-dm").setting("forget_after", json!(30)).start();
    dm_note(&mut fake, &msg(0), json!({}));
    assert!(kept_back(&dm_note(&mut fake, &msg(29), json!({}))));
    assert_eq!(dm_note(&mut fake, &msg(31), json!({})), json!("unchanged"), "31 minutes after the ping");
    assert!(kept_back(&dm_note(&mut fake, &msg(40), json!({}))), "and quiet again after that");
}

#[test]
fn people_who_always_ping_come_from_the_menu() {
    let mut fake = Fake::new("one-ping-per-dm").start();
    fake.menu("always", &ports_harness::real::menu_person(ALICE));
    assert_eq!(fake.storage["always"]["people"][0]["id"], ALICE);
    assert!(fake.calls.iter().any(|c| c.method == "ui.toast"));
    dm_note(&mut fake, &msg(0), json!({}));
    assert_eq!(dm_note(&mut fake, &msg(1), json!({})), json!("unchanged"), "listed: pings every time");
    assert!(kept_back(&dm_note(&mut fake, &msg(2), json!({ "author": BOB, "author_name": "Bob", "title": "Bob" }))), "others stay limited");
    fake.menu("always", &ports_harness::real::menu_person(ALICE));
    assert!(fake.storage["always"]["people"].as_array().unwrap().is_empty(), "the same row takes them off");
    assert!(kept_back(&dm_note(&mut fake, &msg(3), json!({}))));
    fake.assert_clean();
}

#[test]
fn a_garbled_notification_is_quiet() {
    let mut fake = Fake::new("one-ping-per-dm").start();
    assert_eq!(fake.notification(json!({ "room": "", "message": "", "direct": true })), json!("unchanged"));
    assert_eq!(fake.notification(json!({ "room": "x", "message": "n:abc", "direct": true, "author": "" })), json!("unchanged"));
    fake.assert_clean();
}
