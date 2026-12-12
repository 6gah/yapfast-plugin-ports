//! At Someone with the real host's shapes: the person it picks is Discord's
//! `<@snowflake>` whether they were seen on the timeline (`discord:<id>`) or
//! live (bare), and one person seen both ways is one person.
use ports_harness::real::{self, Part::*};
use ports_harness::{Fake, ok};
use serde_json::json;

#[test]
fn a_timeline_author_becomes_a_snowflake_mention() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let history = json!([
        real::timeline_message(&room, &real::message_id("1400000000000000010"), real::ALICE, "Alice", &[Text("a")]),
        real::timeline_message(&room, &real::message_id("1400000000000000011"), real::ME, "Me", &[Text("b")]),
    ]);
    let mut fake = Fake::new("at-someone").answer("messages.history", move |_| ok(history.clone())).start();
    fake.event("room_selected", Some(&room), None, true, json!({}));
    let out = fake.send(&room, "hello @someone");
    assert_eq!(out["changed"]["draft"]["body"], format!("hello <@{}>", real::ALICE), "{out}");
}

#[test]
fn a_live_author_is_the_same_person_as_the_timeline_one() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let history = json!([real::timeline_message(&room, &real::message_id("1400000000000000010"), real::ALICE, "Alice", &[Text("a")])]);
    let mut fake = Fake::new("at-someone").answer("messages.history", move |_| ok(history.clone())).start();
    fake.event("room_selected", Some(&room), None, true, json!({}));
    fake.event("message_create", Some(&room), Some(real::BOB), false, real::message(&room, real::MESSAGE, real::BOB, "Bob", &[Text("hi")]));
    // Alice speaks live too: still two people, never `discord:` in a mention.
    fake.event("message_create", Some(&room), Some(real::ALICE), false, real::message(&room, "1400000000000000012", real::ALICE, "Alice", &[Text("hi")]));
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..40 {
        let body = fake.send(&room, "@someone")["changed"]["draft"]["body"].as_str().unwrap().to_owned();
        assert!(!body.contains("discord:"), "{body}");
        seen.insert(body);
    }
    assert_eq!(seen, [format!("<@{}>", real::ALICE), format!("<@{}>", real::BOB)].into_iter().collect());
}

#[test]
fn settings_and_nobody_to_pick() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let history = json!([real::timeline_message(&room, &real::message_id("1400000000000000010"), real::ME, "Me", &[Text("a")])]);
    let mut fake = Fake::new("at-someone").answer("messages.history", move |_| ok(history.clone())).start();
    fake.event("room_selected", Some(&room), None, true, json!({}));
    assert_eq!(fake.send(&room, "@someone"), json!("unchanged"), "only you spoke and yourself is off");
    fake.change(json!({ "yourself": true }));
    assert_eq!(fake.send(&room, "@someone")["changed"]["draft"]["body"], format!("<@{}>", real::ME));
}
