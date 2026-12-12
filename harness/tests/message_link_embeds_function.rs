//! Message Link Embeds with the real host's shapes: messages are named
//! `d:<snowflake>` (a link carries the bare snowflake), the decorate request
//! gives the rendered body, and a link into a DM is `@me`.
use ports_harness::real::{self, Part::*};
use ports_harness::{Fake, ok, words};
use serde_json::json;

fn link(guild: &str, channel: &str, message: &str) -> String {
    format!("https://discord.com/channels/{guild}/{channel}/{message}")
}

#[test]
fn a_linked_message_the_timeline_holds_is_previewed() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let linked = "1400000000000000050";
    let shown = real::timeline_message(&room, &real::message_id(linked), real::BOB, "Bob", &[Text("the plan is "), User { id: real::ALICE, name: "Alice" }]);
    let history = json!([shown]);
    let mut fake = Fake::new("message-link-embeds").answer("messages.history", move |_| ok(history.clone())).start();
    fake.event("room_selected", Some(&room), None, true, json!({}));
    let body = format!("see {}", link(real::GUILD, real::CHANNEL, linked));
    let decoration = fake.decorate(&room, &real::message_id(real::MESSAGE), "Alice", &body, false);
    assert!(words(&decoration["tree"]).contains("the plan is @Alice"), "the card shows the linked message: {decoration}");
    assert!(fake.called_with("messages.get").is_empty(), "held already, not asked again");
}

#[test]
fn a_live_message_is_held_by_its_snowflake() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let linked = "1400000000000000051";
    let mut fake = Fake::new("message-link-embeds").start();
    fake.event("message_create", Some(&room), Some(real::BOB), false, real::message(&room, linked, real::BOB, "Bob", &[Text("hello there")]));
    let body = link(real::GUILD, real::CHANNEL, linked);
    let decoration = fake.decorate(&room, &real::message_id(real::MESSAGE), "Alice", &body, false);
    assert!(words(&decoration["tree"]).contains("hello there"), "{decoration}");
}

#[test]
fn an_unheld_link_is_asked_for_and_a_dm_link_is_at_me() {
    let dm = real::dm_room(real::DM_CHANNEL);
    let linked = "1400000000000000052";
    let got = real::message(&dm, linked, real::BOB, "Bob", &[Text("secret")]);
    let mut fake = Fake::new("message-link-embeds").answer("messages.get", move |_| ok(got.clone())).start();
    let body = link("@me", real::DM_CHANNEL, linked);
    let first = fake.decorate(&real::room(real::GUILD, real::CHANNEL), &real::message_id(real::MESSAGE), "Alice", &body, false);
    assert_eq!(fake.last("messages.get"), json!({ "room": dm, "message": linked }));
    let _ = first;
    let again = fake.decorate(&real::room(real::GUILD, real::CHANNEL), &real::message_id(real::MESSAGE), "Alice", &body, false);
    assert!(words(&again["tree"]).contains("secret") && words(&again["tree"]).contains("Direct Message"), "{again}");
}

#[test]
fn jump_goes_to_the_linked_message_and_own_posts_can_be_skipped() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let linked = "1400000000000000053";
    let mut fake = Fake::new("message-link-embeds").setting("jump", json!(true)).setting("own", json!(false)).start();
    fake.event("message_create", Some(&room), Some(real::BOB), false, real::message(&room, linked, real::BOB, "Bob", &[Text("x")]));
    let body = link(real::GUILD, real::CHANNEL, linked);
    assert!(fake.decorate(&room, &real::message_id(real::MESSAGE), "Me", &body, true).is_null(), "own messages are off");
    fake.decorate(&room, &real::message_id(real::MESSAGE), "Alice", &body, false);
    fake.click("message", "jump", &real::message_id(real::MESSAGE));
    let jump = fake.last("messages.jump_to");
    assert_eq!(jump["room"], room);
    assert!(!jump["message"].as_str().unwrap().contains("n:"), "{jump}");
}

#[test]
fn a_live_messages_text_reads_as_words_in_the_card() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let linked = "1400000000000000054";
    let mut fake = Fake::new("message-link-embeds").start();
    fake.event("message_create", Some(&room), Some(real::ALICE), false, real::message(&room, linked, real::ALICE, "Alice", &[Text("hey")]));
    fake.event("message_create", Some(&room), Some(real::BOB), false, real::message(&room, linked, real::BOB, "Bob", &[Text("cc "), User { id: real::ALICE, name: "Alice" }, Text(" "), Emoji { name: "wave", id: real::EMOJI, animated: false }, Text(" "), Channel { id: real::CHANNEL, name: "general" }]));
    let decoration = fake.decorate(&room, &real::message_id(real::MESSAGE), "Alice", &link(real::GUILD, real::CHANNEL, linked), false);
    let card = words(&decoration["tree"]);
    assert!(card.contains("cc @Alice :wave: #general"), "{card}");
    assert!(!card.contains("<@") && !card.contains("<:") && !card.contains("<#"), "{card}");
}
