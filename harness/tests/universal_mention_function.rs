//! Universal Mention with the real host's shapes: /mention puts `<@snowflake>`
//! in the composer, a typed `@<snowflake>` becomes one on its way out.
use ports_harness::Fake;
use ports_harness::real::{self, Part::*};
use serde_json::json;

fn seen(fake: &mut Fake) {
    let room = real::room(real::GUILD, real::CHANNEL);
    fake.event("message_create", Some(&room), Some(real::ALICE), false, real::message(&room, real::MESSAGE, real::ALICE, "Alice", &[Text("hi")]));
    let dm = real::dm_room(real::DM_CHANNEL);
    fake.event("message_create", Some(&dm), Some(real::BOB), false, real::message(&dm, "1400000000000000002", real::BOB, "Bob", &[Text("yo")]));
}

#[test]
fn mention_command_inserts_the_snowflake_by_name() {
    let mut fake = Fake::new("universal-mention").setting("remember", json!(true)).start();
    seen(&mut fake);
    let room = real::room(real::GUILD, real::CHANNEL);
    let out = fake.command_in("mention", json!({ "who": "ali" }), &room);
    assert!(out.to_string().contains("Alice"), "{out}");
    assert_eq!(fake.last("composer.insert"), json!({ "room": room, "text": format!("<@{}> ", real::ALICE) }));
    // by id, and by a mention someone pasted
    fake.command_in("mention", json!({ "who": real::BOB }), &room);
    assert_eq!(fake.last("composer.insert")["text"], format!("<@{}> ", real::BOB));
    fake.command_in("mention", json!({ "who": format!("<@!{}>", real::BOB) }), &room);
    assert_eq!(fake.last("composer.insert")["text"], format!("<@{}> ", real::BOB));
}

#[test]
fn dm_only_remembers_only_dms() {
    let mut fake = Fake::new("universal-mention").setting("remember", json!(true)).setting("dm_only", json!(true)).start();
    seen(&mut fake);
    let room = real::room(real::GUILD, real::CHANNEL);
    let out = fake.command_in("mention", json!({ "who": "alice" }), &room);
    assert!(out.to_string().contains("Nobody"), "{out}");
    fake.command_in("mention", json!({ "who": "bob" }), &room);
    assert_eq!(fake.last("composer.insert")["text"], format!("<@{}> ", real::BOB));
}

#[test]
fn a_typed_id_is_wired_when_sent() {
    let mut fake = Fake::new("universal-mention").setting("remember", json!(true)).start();
    let room = real::room(real::GUILD, real::CHANNEL);
    let out = fake.hook("message_pre_send", real::pre_send(&room, &format!("hey @{} and @Bob", real::ALICE), None));
    assert_eq!(out["changed"]["draft"]["body"], format!("hey <@{}> and @Bob", real::ALICE));
    // a raw mention already in it, and the setting off
    assert_eq!(fake.hook("message_pre_send", real::pre_send(&room, &format!("<@{}>", real::ALICE), None)), json!("unchanged"));
    fake.change(json!({ "raw_ids": false }));
    assert_eq!(fake.hook("message_pre_send", real::pre_send(&room, &format!("@{}", real::ALICE), None)), json!("unchanged"));
}
