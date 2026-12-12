//! Unread Count Badge in the helper: messages arriving in a room that isn't open count up as a badge on its row, opening
//! the room takes it away, muted rooms follow their switch, and 99+ caps the number.
use ports_harness::real::{ALICE, CHANNEL, GUILD};
use ports_harness::{Fake, ok};
use serde_json::{Value, json};

fn room() -> String {
    format!("discord:{GUILD}:{CHANNEL}")
}

fn said(fake: &mut Fake, room: &str, text: &str) {
    let view = ports_harness::real::message(room, ports_harness::real::MESSAGE, ALICE, "Alice", &[ports_harness::real::Part::Text(text)]);
    fake.event("message_create", Some(room), Some(ALICE), false, view);
}

fn badge(fake: &Fake) -> Option<String> {
    fake.called_with("ui.mark_row").last().and_then(|mark| mark["badges"][0]["text"].as_str().map(str::to_owned))
}

fn builder() -> ports_harness::Builder {
    Fake::new("unread-count-badge").answer("rooms.list", |_| ok(json!([]))).answer("rooms.get", |_| ok(json!({ "dm": false, "muted": false })))
}

#[test]
fn each_message_counts_up_and_opening_the_room_takes_it_away() {
    let mut fake = builder().start();
    let room = room();
    said(&mut fake, &room, "one");
    assert_eq!(badge(&fake).as_deref(), Some("1"));
    said(&mut fake, &room, "two");
    said(&mut fake, &room, "three");
    assert_eq!(badge(&fake).as_deref(), Some("3"));
    fake.clear();
    fake.event("room_selected", Some(&room), None, false, json!({ "id": room }));
    assert!(fake.called_with("ui.clear_rows").iter().any(|call| call["room"] == json!(room)), "{:?}", fake.methods());
    fake.assert_clean();
}

#[test]
fn a_muted_room_has_no_badge_until_its_switch_is_on() {
    let mut fake = Fake::new("unread-count-badge").answer("rooms.list", |_| ok(json!([]))).answer("rooms.get", |_| ok(json!({ "dm": false, "muted": true }))).start();
    said(&mut fake, &room(), "quiet");
    assert!(fake.called_with("ui.mark_row").is_empty());
    let mut fake = Fake::new("unread-count-badge")
        .setting("show_muted", json!(true))
        .answer("rooms.list", |_| ok(json!([])))
        .answer("rooms.get", |_| ok(json!({ "dm": false, "muted": true })))
        .start();
    said(&mut fake, &room(), "quiet");
    assert_eq!(badge(&fake).as_deref(), Some("1"));
}

#[test]
fn a_room_unread_before_the_count_began_says_one_plus_and_the_limit_caps() {
    let fake = Fake::new("unread-count-badge").answer("rooms.list", |_| ok(json!([{ "id": room_id(), "name": "general", "unread": 1 }]))).start();
    assert_eq!(badge(&fake).as_deref(), Some("1+"));
    let mut fake = Fake::new("unread-count-badge").setting("limit", json!(true)).answer("rooms.list", |_| ok(json!([]))).answer("rooms.get", |_| ok(json!({}))).start();
    for n in 0..100 {
        said(&mut fake, &room(), &format!("m{n}"));
    }
    assert_eq!(badge(&fake).as_deref(), Some("99+"));
}

fn room_id() -> Value {
    json!(room())
}

#[test]
fn a_dm_follows_the_dms_switch() {
    let mut fake = Fake::new("unread-count-badge").setting("dms", json!(false)).answer("rooms.list", |_| ok(json!([]))).answer("rooms.get", |_| ok(json!({ "dm": true }))).start();
    said(&mut fake, "discord:@me:77", "hello");
    assert!(fake.called_with("ui.mark_row").is_empty());
}
