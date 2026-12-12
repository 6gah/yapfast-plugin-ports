//! typing-indicator in the helper: a server channel's typing event marks that channel's row (icon badge, count,
//! tooltip), a message or the settings take it back, DMs are left to Yapfast's own dots.
use ports_harness::Fake;
use serde_json::{Value, json};

const ROOM: &str = "discord:1400000000000000001:1400000000000000002";
const DM: &str = "discord:@me:900";
const ADA: &str = "1400000000000000012";
const BO: &str = "1400000000000000013";

fn typing(fake: &mut Fake, room: &str, person: &str, name: &str) {
    fake.event("typing", Some(room), Some(person), false, json!({ "name": name }));
}

fn marks(fake: &Fake, room: &str) -> Vec<Value> {
    fake.called_with("ui.mark_row").into_iter().filter(|m| m["room"] == room).collect()
}

#[test]
fn starts_with_nothing_drawn() {
    let fake = Fake::new("typing-indicator").start();
    assert!(fake.called_with("ui.mark_row").is_empty());
    fake.assert_clean();
}

#[test]
fn a_channel_row_shows_the_icon_the_count_and_who() {
    let mut fake = Fake::new("typing-indicator").start();
    typing(&mut fake, ROOM, ADA, "Ada");
    let mark = marks(&fake, ROOM).pop().expect("the row is marked");
    assert_eq!(mark["badges"][0]["icon"], "message");
    assert_eq!(mark["badges"][0]["text"], "1");
    assert_eq!(mark["tooltip"], "Ada is typing...");
    typing(&mut fake, ROOM, BO, "Bo");
    assert_eq!(marks(&fake, ROOM).pop().unwrap()["tooltip"], "Ada and Bo are typing...");
    fake.assert_clean();
}

#[test]
fn a_message_takes_the_mark_back() {
    let mut fake = Fake::new("typing-indicator").start();
    typing(&mut fake, ROOM, ADA, "Ada");
    fake.event("message_create", Some(ROOM), Some(ADA), false, json!({}));
    assert!(!fake.called_with("ui.clear_rows").is_empty());
    fake.assert_clean();
}

#[test]
fn dms_and_the_account_itself_do_not_count() {
    let mut fake = Fake::new("typing-indicator").start();
    typing(&mut fake, DM, ADA, "Ada");
    fake.event("typing", Some(ROOM), Some(ADA), true, json!({ "name": "Me" }));
    assert!(fake.called_with("ui.mark_row").is_empty());
    fake.assert_clean();
}

#[test]
fn the_open_channel_can_be_left_out() {
    let mut fake = Fake::new("typing-indicator").setting("include_current_channel", json!(false)).start();
    fake.event("room_selected", Some(ROOM), None, false, json!({}));
    typing(&mut fake, ROOM, ADA, "Ada");
    assert!(marks(&fake, ROOM).is_empty());
    fake.assert_clean();
}

#[test]
fn ignored_people_and_the_mode_settings_change_the_mark() {
    let mut fake = Fake::new("typing-indicator").setting("indicator_mode", json!("dots")).setting("tooltip", json!(false)).setting("ignored_people", json!([BO])).start();
    typing(&mut fake, ROOM, BO, "Bo");
    assert!(marks(&fake, ROOM).is_empty());
    typing(&mut fake, ROOM, ADA, "Ada");
    let mark = marks(&fake, ROOM).pop().unwrap();
    assert!(mark["badges"][0]["text"].as_str().is_none_or(str::is_empty));
    assert!(mark.get("tooltip").is_none());
    fake.assert_clean();
}

#[test]
fn server_tiles_get_a_mark_when_asked() {
    let mut fake = Fake::new("typing-indicator").setting("server_tiles", json!(true)).start();
    typing(&mut fake, ROOM, ADA, "Ada");
    assert!(fake.place("server", "discord:1400000000000000001").is_some());
    fake.assert_clean();
}
