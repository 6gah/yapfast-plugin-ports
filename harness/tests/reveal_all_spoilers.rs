//! Reveal All Spoilers in the helper: a key-click on a message asks for its spoilers to be uncovered.
use ports_harness::Fake;
use serde_json::{Value, json};

const ROOM: &str = "discord:111111111111111111:222222222222222222";
const MSG: &str = "d:333333333333333333";

fn reveals(fake: &Fake) -> Vec<Value> {
    fake.calls.iter().filter(|call| call.method == "messages.reveal_spoilers").map(|call| call.payload.clone()).collect()
}

#[test]
fn ctrl_click_uncovers_that_message_only() {
    let mut fake = Fake::new("reveal-all-spoilers").start();
    fake.message_click(ROOM, MSG, 1, false, &["ctrl"]);
    assert_eq!(reveals(&fake), [json!({ "room": ROOM, "message": MSG })]);
    fake.assert_clean();
}

#[test]
fn ctrl_shift_click_uncovers_the_whole_conversation() {
    let mut fake = Fake::new("reveal-all-spoilers").start();
    fake.message_click(ROOM, MSG, 1, true, &["ctrl", "shift"]);
    assert_eq!(reveals(&fake), [json!({ "room": ROOM })]);
}

#[test]
fn plain_and_other_keys_do_nothing() {
    let mut fake = Fake::new("reveal-all-spoilers").start();
    fake.message_click(ROOM, MSG, 1, false, &[]);
    fake.message_click(ROOM, MSG, 1, false, &["shift"]);
    fake.message_click(ROOM, MSG, 1, false, &["alt"]);
    fake.message_click(ROOM, MSG, 1, false, &["ctrl", "alt"]);
    fake.message_click(ROOM, MSG, 2, false, &[]);
    assert!(reveals(&fake).is_empty());
    fake.assert_clean();
}

#[test]
fn the_key_setting_picks_the_key() {
    let mut fake = Fake::new("reveal-all-spoilers").setting("key", json!("alt")).start();
    fake.message_click(ROOM, MSG, 1, false, &["ctrl"]);
    assert!(reveals(&fake).is_empty());
    fake.message_click(ROOM, MSG, 1, false, &["alt"]);
    assert_eq!(reveals(&fake).len(), 1);
}

#[test]
fn the_conversation_reach_can_go() {
    let mut fake = Fake::new("reveal-all-spoilers").setting("chat", json!(false)).start();
    fake.message_click(ROOM, MSG, 1, false, &["ctrl", "shift"]);
    assert_eq!(reveals(&fake), [json!({ "room": ROOM, "message": MSG })]);
}

#[test]
fn a_double_click_works_only_when_asked() {
    let mut fake = Fake::new("reveal-all-spoilers").start();
    fake.message_click(ROOM, MSG, 2, false, &[]);
    assert!(reveals(&fake).is_empty());
    let mut fake = Fake::new("reveal-all-spoilers").setting("double", json!(true)).start();
    fake.message_click(ROOM, MSG, 2, false, &[]);
    assert_eq!(reveals(&fake), [json!({ "room": ROOM, "message": MSG })]);
    fake.assert_clean();
}
