//! Notification Title in the helper: a message notification's title is put together as the settings say (name,
//! reply, place), the scope limits where, DND and held-back state stay as Yapfast gave them, and errors are quiet.
use ports_harness::real::{ALICE, CHANNEL, DM_CHANNEL, GUILD};
use ports_harness::Fake;
use serde_json::{Value, json};

fn server() -> String {
    format!("discord:{GUILD}:{CHANNEL}")
}

fn dm() -> String {
    format!("discord:@me:{DM_CHANNEL}")
}

/// d:3 is a plain message, d:4 a reply to Bob, d:6 a reply to Cy, whatever room it is in.
fn builder() -> ports_harness::Builder {
    Fake::new("notification-title")
}

fn note(fake: &mut Fake, room: &str, message: &str) -> Value {
    let direct = room.starts_with("discord:@me");
    let title = if direct { "Ann" } else { "Ann in #general (Friends)" };
    let (reply, name) = match message {
        "d:4" => ("77", "Bob"),
        "d:6" => ("78", "Cy"),
        _ => ("", ""),
    };
    fake.notification(json!({ "room": room, "message": message, "author": ALICE, "title": title, "direct": direct, "reply_author": reply, "reply_author_name": name }))
}

fn title(outcome: &Value) -> Option<String> {
    outcome["changed"]["notification"]["title"].as_str().map(str::to_owned)
}

#[test]
fn starts_with_no_settings_and_draws_its_page() {
    let mut fake = builder().start();
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("Title") && page.contains("Where titles are changed"), "{page}");
    assert_eq!(title(&note(&mut fake, &server(), "d:3")).as_deref(), Some("Ann\n(#general, Friends)"));
    fake.keep_drawings("notification-title");
    fake.assert_clean();
}

#[test]
fn a_dm_has_no_place_and_nothing_to_change() {
    let mut fake = builder().start();
    assert_eq!(note(&mut fake, &dm(), "d:3"), json!("unchanged"));
    fake.assert_clean();
}

#[test]
fn a_reply_names_who_it_answers() {
    let mut fake = builder().start();
    assert_eq!(title(&note(&mut fake, &server(), "d:4")).as_deref(), Some("Ann replied to Bob\n(#general, Friends)"));
    assert_eq!(title(&note(&mut fake, &dm(), "d:4")).as_deref(), Some("Ann replied to Bob"), "a DM reply has no place");
    assert_eq!(title(&note(&mut fake, &server(), "d:6")).as_deref(), Some("Ann replied to Cy\n(#general, Friends)"));
    fake.assert_clean();
}

#[test]
fn a_reply_in_a_room_that_is_not_open_still_names_who_it_answers() {
    let mut fake = builder().start();
    let other = format!("discord:{GUILD}:999");
    assert_eq!(title(&note(&mut fake, &other, "d:4")).as_deref(), Some("Ann replied to Bob\n(#general, Friends)"));
    assert!(!fake.calls.iter().any(|c| c.method == "messages.get" || c.method == "rooms.selected"), "no reads at all");
    fake.assert_clean();
}

#[test]
fn a_show_through_in_do_not_disturb_is_kept() {
    let mut fake = builder().start();
    let out = fake.notification(json!({ "room": server(), "message": "d:3", "author": ALICE, "title": "Ann in #general (Friends)", "dnd": true, "show": true }));
    assert_eq!(out["changed"]["notification"]["show"], json!(true), "another plugin's show-through stays");
    assert_eq!(out["changed"]["notification"]["title"], json!("Ann\n(#general, Friends)"));
}

#[test]
fn every_setting_changes_the_title() {
    let mut one = builder().setting("layout", json!("one_line")).start();
    assert_eq!(title(&note(&mut one, &server(), "d:3")).as_deref(), Some("Ann (#general, Friends)"));
    let mut no_server = builder().setting("show_server", json!(false)).start();
    assert_eq!(title(&note(&mut no_server, &server(), "d:3")).as_deref(), Some("Ann\n(#general)"));
    let mut no_place = builder().setting("show_place", json!(false)).start();
    assert_eq!(title(&note(&mut no_place, &server(), "d:3")).as_deref(), Some("Ann"));
    let mut no_reply = builder().setting("show_reply", json!(false)).start();
    assert_eq!(title(&note(&mut no_reply, &server(), "d:4")).as_deref(), Some("Ann\n(#general, Friends)"));
}

#[test]
fn dnd_and_held_back_stay_as_yapfast_gave_them() {
    let mut fake = builder().start();
    let dnd = fake.notification(json!({ "room": server(), "message": "d:3", "author": ALICE, "title": "Ann in #general (Friends)", "dnd": true, "show": false }));
    assert_eq!(dnd["changed"]["notification"]["show"], json!(false), "held in Do Not Disturb");
    assert_eq!(dnd["changed"]["notification"]["title"], json!("Ann\n(#general, Friends)"));
    let shown = note(&mut fake, &server(), "d:3");
    assert_eq!(shown["changed"]["notification"]["show"], json!(true));
    assert_eq!(shown["changed"]["notification"]["body"], json!("hi"), "the body is not touched");
}

#[test]
fn the_scope_limits_where_titles_change() {
    let mut except = builder().stored("scope", json!({ "allow": false, "servers": [{ "id": GUILD, "name": "Guild" }], "channels": [] })).start();
    assert_eq!(note(&mut except, &server(), "d:3"), json!("unchanged"), "a server left out");
    let mut only = builder().stored("scope", json!({ "allow": true, "servers": [{ "id": GUILD, "name": "Guild" }], "channels": [] })).start();
    assert!(title(&note(&mut only, &server(), "d:3")).is_some());
    assert_eq!(note(&mut only, &dm(), "d:4"), json!("unchanged"), "only the listed server");
}

#[test]
fn an_unknown_title_or_a_garbled_notification_is_quiet() {
    let mut fake = builder().start();
    assert_eq!(fake.notification(json!({ "title": "Something else entirely" })), json!("unchanged"));
    assert_eq!(fake.notification(json!({ "room": "", "message": "", "author": "", "author_name": "", "title": "" })), json!("unchanged"));
    assert!(title(&fake.notification(json!({ "message": "n:abc" }))).is_some(), "a message that is not Discord's still gets its title");
    fake.assert_clean();
}
