//! Quick Reply, function pass: a step reaches `discord.start_reply` / `start_edit` with the
//! message id the host gave; blocked people are skipped whichever id shape the history carries;
//! it works when started with the room already open.
use ports_harness::real::{self, Part::*};
use ports_harness::{Fake, ok};
use serde_json::{Value, json};

fn room() -> String {
    real::room(real::GUILD, real::CHANNEL)
}

fn shown(id: &str, author: &str, at: u64) -> Value {
    let mut view = real::timeline_message(&room(), &real::message_id(id), author, "Someone", &[Text("hi")]);
    view["at"] = json!(at);
    view
}

fn keybind(fake: &mut Fake, action: &str) {
    fake.input(json!({ "kind": "keybind", "action": action }));
}

const M1: &str = "1400000000000000011";
const M2: &str = "1400000000000000012";
const M3: &str = "1400000000000000013";

#[test]
fn steps_through_the_timeline_with_item_ids() {
    let history = json!([shown(M1, real::ALICE, 1), shown(M2, real::BOB, 2), shown(M3, real::ME, 3)]);
    let mut fake = Fake::new("quick-reply").setting("reply_own", json!(false)).answer("messages.history", move |_| ok(history.clone())).start();
    fake.event("room_selected", Some(&room()), None, false, real::room_view(&room(), "general"));
    keybind(&mut fake, "reply_up");
    // reply_own is off: the newest of the others is Bob's.
    assert_eq!(fake.last("discord.start_reply"), json!({ "room": room(), "message": format!("d:{M2}") }));
    keybind(&mut fake, "reply_up");
    assert_eq!(fake.last("discord.start_reply")["message"], format!("d:{M1}"));
    keybind(&mut fake, "edit_up");
    assert_eq!(fake.last("discord.start_edit"), json!({ "room": room(), "message": format!("d:{M3}") }));
}

#[test]
fn a_blocked_person_is_skipped_in_both_id_shapes() {
    // History of the open room names authors `discord:<id>`, live events bare; people.blocked is bare.
    let history = json!([shown(M1, real::ALICE, 1), shown(M2, real::BOB, 2)]);
    let mut fake = Fake::new("quick-reply")
        .answer("messages.history", move |_| ok(history.clone()))
        .answer("people.blocked", |_| ok(json!([{ "id": real::BOB, "name": "Bob" }])))
        .start();
    fake.event("room_selected", Some(&room()), None, false, real::room_view(&room(), "general"));
    keybind(&mut fake, "reply_up");
    assert_eq!(fake.last("discord.start_reply")["message"], format!("d:{M1}"), "Bob is blocked");
    let live = real::message(&room(), M3, real::BOB, "Bob", &[Text("yo")]);
    fake.event("message_create", Some(&room()), Some(real::BOB), false, live);
    fake.clear();
    keybind(&mut fake, "reply_down");
    assert!(fake.called_with("discord.start_reply").is_empty(), "Bob's live message is skipped too");
    fake.change(json!({ "ignore_blocked": false }));
    keybind(&mut fake, "reply_down");
    assert_eq!(fake.last("discord.start_reply")["message"], format!("d:{M2}"));
}

#[test]
fn settings_change_who_and_how() {
    let history = json!([shown(M1, real::ALICE, 1), shown(M2, real::ME, 2)]);
    let mut fake = Fake::new("quick-reply")
        .setting("reply_own", json!(true))
        .setting("jump", json!(true))
        .answer("messages.history", move |_| ok(history.clone()))
        .start();
    fake.event("room_selected", Some(&room()), None, false, real::room_view(&room(), "general"));
    keybind(&mut fake, "reply_up");
    assert_eq!(fake.last("discord.start_reply")["message"], format!("d:{M2}"), "own messages allowed");
    assert_eq!(fake.last("messages.jump_to"), json!({ "room": room(), "message": format!("d:{M2}") }));
    keybind(&mut fake, "reply_up");
    keybind(&mut fake, "reply_up");
    assert_eq!(fake.last("discord.start_reply")["message"], format!("d:{M1}"), "stays at the oldest");
    fake.change(json!({ "at_end": "wrap" }));
    keybind(&mut fake, "reply_up");
    assert_eq!(fake.last("discord.start_reply")["message"], format!("d:{M2}"), "wraps");
}

#[test]
fn works_when_started_after_the_room_was_opened() {
    let history = json!([shown(M1, real::ALICE, 1)]);
    let open = room();
    let mut fake = Fake::new("quick-reply")
        .answer("rooms.selected", move |_| ok(real::room_view(&open, "general")))
        .answer("messages.history", move |_| ok(history.clone()))
        .start();
    keybind(&mut fake, "reply_up");
    assert_eq!(fake.last("discord.start_reply"), json!({ "room": room(), "message": format!("d:{M1}") }));
}
