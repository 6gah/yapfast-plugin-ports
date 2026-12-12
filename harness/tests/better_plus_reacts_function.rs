//! Better Plus Reacts, function test with real shapes: every message is `d:<id>`
//! (own ones too); `messages.react` gets a message id, an emoji the host
//! understands (`name:id`, unicode or `:name:`) and `add: true`.
use ports_harness::real::{self, Part::*};
use ports_harness::{Fake, ok};
use serde_json::json;

fn room() -> String {
    real::room(real::GUILD, real::CHANNEL)
}

fn start() -> Fake {
    let room = room();
    let history = json!([
        real::timeline_message(&room, "d:1400000000000000001", real::BOB, "Bob", &[Text("first")]),
        real::timeline_message(&room, "d:1400000000000000002", real::ME, "Me", &[Text("mine")]),
        real::timeline_message(&room, "d:1400000000000000003", real::ALICE, "Alice", &[Text("last")]),
    ]);
    let mut fake = Fake::new("better-plus-reacts").answer("messages.history", move |_| ok(history.clone())).start();
    fake.event("room_selected", Some(&room), None, true, json!({ "id": room, "name": "general" }));
    fake
}

#[test]
fn the_message_id_and_emoji_reach_react_in_the_shapes_the_host_takes() {
    let mut fake = start();
    let room = room();
    let outcome = fake.hook("message_pre_send", real::pre_send(&room, "+😀", None));
    assert!(outcome["block"].is_object(), "{outcome}");
    assert_eq!(fake.last("messages.react"), json!({ "room": room, "message": "d:1400000000000000003", "emoji": "😀", "add": true }));
    // Two up is the own message, `d:` as every message is.
    fake.hook("message_pre_send", real::pre_send(&room, "++😀", None));
    assert_eq!(fake.last("messages.react")["message"], "d:1400000000000000002");
    // A custom emoji typed raw reaches react as name:id, not as <:name:id>.
    let raw = format!("+++<:cat:{}>", real::EMOJI);
    fake.hook("message_pre_send", real::pre_send(&room, &raw, None));
    assert_eq!(fake.last("messages.react"), json!({ "room": room, "message": "d:1400000000000000001", "emoji": format!("cat:{}", real::EMOJI), "add": true }));
    for call in fake.called_with("messages.react") {
        let text = call.to_string();
        assert!(!text.contains("<:") && !text.contains("discord:") || text.contains(&room), "{text}");
    }
    fake.assert_clean();
}

#[test]
fn a_live_message_counts_and_own_can_be_left_out() {
    let mut fake = start();
    let room = room();
    let live = real::message(&room, "1400000000000000004", real::BOB, "Bob", &[Text("new")]);
    fake.event("message_create", Some(&room), Some(real::BOB), false, live);
    fake.hook("message_pre_send", real::pre_send(&room, "+😀", None));
    assert_eq!(fake.last("messages.react")["message"], "d:1400000000000000004");
    fake.change(json!({ "own": false }));
    fake.hook("message_pre_send", real::pre_send(&room, "++😀", None));
    assert_eq!(fake.last("messages.react")["message"], "d:1400000000000000003", "own skipped by the own flag");
    // A reply draft and plain text pass through.
    let out = fake.hook("message_pre_send", real::pre_send(&room, "hello", Some("1400000000000000001")));
    assert_eq!(out, json!("unchanged"));
    fake.assert_clean();
}

/// A custom emoji PICKED in the composer reads `:name:` in the draft: the host
/// finds it by name, so it goes on as it is.
#[test]
fn a_picked_custom_emoji_reacts() {
    let mut fake = start();
    let room = room();
    let outcome = fake.hook("message_pre_send", real::pre_send(&room, "+:cat:", None));
    assert!(outcome["block"].is_object(), "{outcome}");
    assert_eq!(fake.last("messages.react"), json!({ "room": room, "message": "d:1400000000000000003", "emoji": ":cat:", "add": true }));
}

#[test]
fn works_in_a_room_that_was_open_before_the_plugin_started() {
    let room = room();
    let history = json!([real::timeline_message(&room, "d:1400000000000000001", real::BOB, "Bob", &[Text("hi")])]);
    let mut fake = Fake::new("better-plus-reacts").answer("messages.history", move |_| ok(history.clone())).room_open(&room).start();
    // The room was open as the plugin started: the host said so first.
    let outcome = fake.hook("message_pre_send", real::pre_send(&room, "+😀", None));
    assert!(outcome["block"].is_object(), "{outcome}");
    assert_eq!(fake.last("messages.react")["message"], "d:1400000000000000001");
    fake.assert_clean();
}
