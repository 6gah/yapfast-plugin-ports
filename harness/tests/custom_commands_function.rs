//! Custom Commands with the real shapes: /tag posts to the room the command was typed
//! in (the command carries it), and the inline prefix works on the draft as typed.
use ports_harness::{Fake, ok, real};
use serde_json::json;

fn room() -> String {
    real::room(real::GUILD, real::CHANNEL)
}

#[test]
fn a_tag_is_sent_to_the_room_it_was_typed_in_even_if_no_room_selected_was_seen() {
    let mut fake = Fake::new("custom-commands")
        .setting("tags", json!([{ "name": "hi", "text": "Hello {{who=everyone}}! @Bob see <#1300000000000000002>", "private": false }]))
        .answer("rooms.selected", |_| ok(real::room_view(&real::room(real::GUILD, real::CHANNEL), "general")))
        .start();
    // Typed in a thread; the plugin only ever heard about another room.
    let thread = real::room(real::GUILD, real::THREAD);
    let outcome = fake.command_in("tag", json!({ "name": "hi", "args": "who=Ada" }), &thread);
    assert_eq!(outcome, json!("none"));
    // Posted to the room it was typed in, text exactly as saved (the host wires @Bob on send).
    assert_eq!(fake.last("messages.send"), json!({ "room": thread, "body": "Hello Ada! @Bob see <#1300000000000000002>" }));
}

#[test]
fn a_private_tag_is_only_shown_and_a_public_one_goes_to_the_command_room() {
    let mut fake = Fake::new("custom-commands").setting("tags", json!([{ "name": "hi", "text": "yo", "private": true }])).start();
    assert_eq!(fake.command_in("tag", json!({ "name": "hi" }), &room())["notice"]["text"], "yo");
    assert!(fake.called_with("messages.send").is_empty());
    assert_eq!(fake.command_in("tag", json!({ "name": "hi", "private": false }), &room()), json!("none"));
    assert_eq!(fake.last("messages.send"), json!({ "room": room(), "body": "yo" }));
}

#[test]
fn the_inline_prefix_expands_the_draft_as_typed() {
    let mut fake = Fake::new("custom-commands")
        .setting("tags", json!([{ "name": "shrug", "text": "¯\\_(ツ)_/¯", "private": false }]))
        .setting("inline", json!(";;"))
        .start();
    let out = fake.hook("message_pre_send", real::pre_send(&room(), "@Alice meh ;;shrug", Some(real::MESSAGE)));
    assert_eq!(out["changed"]["draft"]["body"], "@Alice meh ¯\\_(ツ)_/¯");
    assert_eq!(out["changed"]["draft"]["reply_to"], "d:1400000000000000001", "the reply stays");
    fake.change(json!({ "inline": "" }));
    assert_eq!(fake.hook("message_pre_send", real::pre_send(&room(), "x ;;shrug", None)), json!("unchanged"));
}
