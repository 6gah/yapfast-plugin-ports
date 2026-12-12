//! Silence Users in the helper: a silenced person's notifications are kept back, nobody else's; every setting
//! changes what is let through; the people list, the scope and the user menu row; start-up and errors.
use ports_harness::Fake;
use ports_harness::real::{ALICE, BOB, CHANNEL, DM_CHANNEL, GUILD, menu_person};
use serde_json::{Value, json};

fn server() -> String {
    format!("discord:{GUILD}:{CHANNEL}")
}

fn dm() -> String {
    format!("discord:@me:{DM_CHANNEL}")
}

fn note(fake: &mut Fake, room: &str, author: &str, extra: Value) -> Value {
    let direct = room.starts_with("discord:@me");
    let mut subject = json!({ "room": room, "message": "d:7", "author": author, "author_name": "Ann", "title": "Ann", "direct": direct, "mention": !direct });
    for (key, value) in extra.as_object().cloned().unwrap_or_default() {
        subject[key] = value;
    }
    fake.notification(subject)
}

fn kept_back(outcome: &Value) -> bool {
    outcome["changed"]["notification"]["show"] == json!(false)
}

fn with_alice() -> Fake {
    Fake::new("silence-users").stored("silenced", json!({ "allow": true, "people": [{ "id": ALICE, "name": "Ann" }] })).start()
}

#[test]
fn starts_with_no_settings_and_draws_its_page() {
    let mut fake = Fake::new("silence-users").start();
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("What stays quiet") && page.contains("Silenced people") && page.contains("Where they are silenced"), "{page}");
    assert_eq!(note(&mut fake, &server(), ALICE, json!({})), json!("unchanged"), "nobody is silenced yet");
    fake.assert_clean();
}

#[test]
fn only_the_silenced_person_is_kept_back() {
    let mut fake = with_alice();
    assert!(kept_back(&note(&mut fake, &server(), ALICE, json!({}))), "their mention in a server");
    assert!(kept_back(&note(&mut fake, &dm(), ALICE, json!({}))), "their DM, as the original's code does");
    assert_eq!(note(&mut fake, &server(), BOB, json!({ "author_name": "Bob" })), json!("unchanged"), "someone else");
    assert_eq!(note(&mut fake, &server(), ALICE, json!({ "show": false, "dnd": true })), json!("unchanged"), "a notification not to show is left alone");
    fake.assert_clean();
}

#[test]
fn what_to_silence_and_dms_follow_their_settings() {
    let people = json!({ "allow": true, "people": [{ "id": ALICE, "name": "Ann" }] });
    let mut mentions = Fake::new("silence-users").setting("what", json!("mentions")).stored("silenced", people.clone()).start();
    assert!(kept_back(&note(&mut mentions, &server(), ALICE, json!({ "mention": true }))));
    assert_eq!(note(&mut mentions, &server(), ALICE, json!({ "mention": false })), json!("unchanged"), "a plain message still notifies");
    assert_eq!(note(&mut mentions, &dm(), ALICE, json!({ "mention": false })), json!("unchanged"));

    let mut no_dms = Fake::new("silence-users").setting("in_dms", json!(false)).stored("silenced", people).start();
    assert_eq!(note(&mut no_dms, &dm(), ALICE, json!({})), json!("unchanged"), "DMs untouched");
    assert!(kept_back(&note(&mut no_dms, &server(), ALICE, json!({}))));
}

#[test]
fn the_scope_limits_where_they_are_silenced() {
    let people = json!({ "allow": true, "people": [{ "id": ALICE, "name": "Ann" }] });
    let mut except = Fake::new("silence-users")
        .stored("silenced", people.clone())
        .stored("scope", json!({ "allow": false, "servers": [{ "id": GUILD, "name": "Guild" }], "channels": [] }))
        .start();
    assert_eq!(note(&mut except, &server(), ALICE, json!({})), json!("unchanged"), "a server left out");
    assert!(kept_back(&note(&mut except, &dm(), ALICE, json!({}))));

    let mut only = Fake::new("silence-users")
        .stored("silenced", people)
        .stored("scope", json!({ "allow": true, "servers": [{ "id": GUILD, "name": "Guild" }], "channels": [] }))
        .start();
    assert!(kept_back(&note(&mut only, &server(), ALICE, json!({}))));
    assert_eq!(note(&mut only, &dm(), ALICE, json!({})), json!("unchanged"), "only the listed server");
}

#[test]
fn the_user_menu_row_silences_and_unsilences() {
    let mut fake = Fake::new("silence-users").start();
    fake.menu("toggle", &menu_person(ALICE));
    assert_eq!(fake.storage["silenced"]["people"][0]["id"], ALICE);
    assert!(fake.calls.iter().any(|c| c.method == "ui.toast"));
    assert!(kept_back(&note(&mut fake, &server(), ALICE, json!({}))));
    fake.menu("toggle", &menu_person(ALICE));
    assert!(fake.storage["silenced"]["people"].as_array().unwrap().is_empty(), "the same row takes them off");
    assert_eq!(note(&mut fake, &server(), ALICE, json!({})), json!("unchanged"));
    fake.assert_clean();
}

#[test]
fn a_garbled_notification_is_quiet() {
    let mut fake = with_alice();
    assert_eq!(fake.notification(json!({ "room": "", "message": "", "author": "" })), json!("unchanged"));
    assert_eq!(fake.notification(json!({ "room": "x", "message": "n:abc", "direct": true })), json!("unchanged"));
    fake.assert_clean();
}
