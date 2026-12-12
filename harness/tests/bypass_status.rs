//! Bypass Status in the helper: while the status is Do Not Disturb a listed person's DM, a listed server's or
//! channel's mention and a listed group chat's messages are shown, nothing else is; every setting changes what is
//! let through; the lists and the menu rows; start-up and errors.
use ports_harness::Fake;
use ports_harness::real::{ALICE, BOB, CHANNEL, DM_CHANNEL, GUILD, menu_person, menu_server};
use serde_json::{Value, json};

fn server() -> String {
    format!("discord:{GUILD}:{CHANNEL}")
}

fn dm() -> String {
    format!("discord:@me:{DM_CHANNEL}")
}

/// A notification as the host holds it in Do Not Disturb (`dnd`, `show: false`) unless `extra` says otherwise.
fn note(fake: &mut Fake, room: &str, author: &str, mention: bool, extra: Value) -> Value {
    let direct = room.starts_with("discord:@me");
    let mut subject = json!({ "room": room, "message": "d:7", "author": author, "author_name": "Ann", "title": "Ann", "direct": direct, "mention": mention, "dnd": true, "show": false });
    for (key, value) in extra.as_object().cloned().unwrap_or_default() {
        subject[key] = value;
    }
    fake.notification(subject)
}

fn shown(outcome: &Value) -> bool {
    outcome["changed"]["notification"]["show"] == json!(true)
}

fn with_alice() -> Fake {
    Fake::new("bypass-status").stored("people", json!({ "allow": true, "people": [{ "id": ALICE, "name": "Ann" }] })).start()
}

fn with_server() -> Fake {
    Fake::new("bypass-status").stored("places", json!({ "allow": true, "servers": [{ "id": GUILD, "name": "Guild" }], "channels": [] })).start()
}

#[test]
fn starts_with_no_settings_and_draws_its_page() {
    let mut fake = Fake::new("bypass-status").start();
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("What breaks through") && page.contains("People who break through") && page.contains("Servers that break through"), "{page}");
    assert_eq!(note(&mut fake, &dm(), ALICE, true, json!({})), json!("unchanged"), "nobody is listed yet");
    fake.assert_clean();
}

#[test]
fn a_listed_persons_dm_shows_through_do_not_disturb_and_nobody_elses() {
    let mut fake = with_alice();
    assert!(shown(&note(&mut fake, &dm(), ALICE, false, json!({}))), "their DM, mention or not");
    assert_eq!(note(&mut fake, &dm(), BOB, false, json!({ "author_name": "Bob" })), json!("unchanged"), "someone else");
    assert_eq!(note(&mut fake, &server(), ALICE, true, json!({})), json!("unchanged"), "their mention in a server stays held by default");
    assert_eq!(note(&mut fake, &dm(), ALICE, false, json!({ "dnd": false, "show": true })), json!("unchanged"), "outside Do Not Disturb nothing is changed");
    fake.assert_clean();
}

#[test]
fn people_in_servers_lets_their_mentions_through() {
    let people = json!({ "allow": true, "people": [{ "id": ALICE, "name": "Ann" }] });
    let mut fake = Fake::new("bypass-status").setting("people_in_servers", json!(true)).stored("people", people).start();
    assert!(shown(&note(&mut fake, &server(), ALICE, true, json!({}))));
    assert_eq!(note(&mut fake, &server(), ALICE, false, json!({})), json!("unchanged"), "a plain message in a server is still held");
}

#[test]
fn a_listed_server_lets_mentions_through_or_everything() {
    let mut mentions = with_server();
    assert!(shown(&note(&mut mentions, &server(), BOB, true, json!({}))), "a mention anywhere in the server");
    assert_eq!(note(&mut mentions, &server(), BOB, false, json!({})), json!("unchanged"), "no mention");
    assert_eq!(note(&mut mentions, &dm(), BOB, true, json!({})), json!("unchanged"), "a DM is not in the server");

    let mut all = Fake::new("bypass-status")
        .setting("places_what", json!("all"))
        .stored("places", json!({ "allow": true, "servers": [{ "id": GUILD, "name": "Guild" }], "channels": [] }))
        .start();
    assert!(shown(&note(&mut all, &server(), BOB, false, json!({}))), "every notification of the server");
}

#[test]
fn a_listed_channel_or_group_chat_is_covered() {
    let mut fake = Fake::new("bypass-status")
        .stored("places", json!({ "allow": true, "servers": [], "channels": [{ "id": server(), "name": "general" }, { "id": dm(), "name": "Group" }] }))
        .start();
    assert!(shown(&note(&mut fake, &server(), BOB, true, json!({}))));
    assert_eq!(note(&mut fake, &server(), BOB, false, json!({})), json!("unchanged"));
    assert!(shown(&note(&mut fake, &dm(), BOB, false, json!({}))), "a listed group chat lets every message through");
}

#[test]
fn the_menu_rows_add_and_remove() {
    let mut fake = Fake::new("bypass-status").start();
    fake.menu("person", &menu_person(ALICE));
    assert!(shown(&note(&mut fake, &dm(), ALICE, false, json!({}))), "added from the person's menu");
    fake.menu("person", &menu_person(ALICE));
    assert_eq!(note(&mut fake, &dm(), ALICE, false, json!({})), json!("unchanged"), "the same row takes them off");

    fake.menu("server", &menu_server(GUILD));
    assert!(shown(&note(&mut fake, &server(), BOB, true, json!({}))), "a server added from its menu");
    fake.menu("server", &menu_server(GUILD));
    assert_eq!(note(&mut fake, &server(), BOB, true, json!({})), json!("unchanged"));

    fake.menu("place", &dm());
    assert!(shown(&note(&mut fake, &dm(), BOB, false, json!({}))), "a group chat added from its menu");
    fake.menu("place", &dm());
    assert_eq!(note(&mut fake, &dm(), BOB, false, json!({})), json!("unchanged"));
    fake.assert_clean();
}

#[test]
fn a_bad_menu_target_is_quiet() {
    let mut fake = Fake::new("bypass-status").start();
    fake.menu("person", "not-an-id");
    fake.menu("nothing", "x");
    fake.assert_clean();
}

fn alice_with(setting: &str, value: Value) -> Fake {
    Fake::new("bypass-status").setting(setting, value).stored("people", json!({ "allow": true, "people": [{ "id": ALICE, "name": "Ann" }] })).start()
}

#[test]
fn silent_messages_stay_held_unless_asked() {
    let mut fake = with_alice();
    assert_eq!(note(&mut fake, &dm(), ALICE, false, json!({ "silent": true })), json!("unchanged"));
    let mut loud = alice_with("respect_silent", json!(false));
    assert!(shown(&note(&mut loud, &dm(), ALICE, false, json!({ "silent": true }))));
}

#[test]
fn the_sound_setting_answers_quiet() {
    let mut fake = with_alice();
    assert_ne!(note(&mut fake, &dm(), ALICE, false, json!({}))["changed"]["notification"]["quiet"], json!(true));
    let mut hushed = alice_with("play_sound", json!(false));
    assert_eq!(note(&mut hushed, &dm(), ALICE, false, json!({}))["changed"]["notification"]["quiet"], json!(true));
}

#[test]
fn the_status_to_use_picks_what_holds_notifications_back() {
    let mut idle = alice_with("status_to_use", json!("idle"));
    assert_eq!(note(&mut idle, &dm(), ALICE, false, json!({})), json!("unchanged"), "Do Not Disturb is not the chosen status");
    assert!(shown(&note(&mut idle, &dm(), ALICE, false, json!({ "dnd": false, "status": "idle" }))));
}
