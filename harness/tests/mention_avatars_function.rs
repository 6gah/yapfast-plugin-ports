//! Mention Avatars with the real host's shapes: who is mentioned comes from the
//! raw text (live `body_raw`, or the timeline's restored `<@id>`), the picture
//! sits beside the mention by the bare snowflake, and "me" is `account.me`'s id.
use ports_harness::real::{self, Part::*};
use ports_harness::{Fake, ok};
use serde_json::json;

const PIC: &str = "https://cdn.discordapp.com/avatars/1206166457415639042/b.png?size=128";

fn fake() -> ports_harness::Builder {
    Fake::new("mention-avatars")
        .answer("account.me", |_| ok(json!({ "id": real::ACCOUNT_ID, "name": "me", "avatar": "https://cdn.discordapp.com/avatars/1100000000000000001/m.png?size=128" })))
        .answer("people.get", |payload| match payload["person"].as_str() {
            Some(real::BOB) => ok(json!({ "id": real::BOB, "name": "bob", "display_name": "Bob", "avatar": PIC })),
            Some(real::ME) => ok(json!({ "id": real::ME, "name": "me", "avatar": "https://cdn.discordapp.com/avatars/1100000000000000001/m.png?size=128" })),
            _ => ports_harness::denied("nobody"),
        })
}

fn parts() -> [real::Part<'static>; 4] {
    [Text("hey "), User { id: real::BOB, name: "Bob" }, Text(" and "), User { id: real::ME, name: "Me" }]
}

#[test]
fn a_live_message_puts_avatars_beside_the_bare_ids() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let mut fake = fake().start();
    let live = real::message(&room, real::MESSAGE, real::ALICE, "Alice", &parts());
    fake.event("message_create", Some(&room), Some(real::ALICE), false, live);
    let asked: Vec<_> = fake.called_with("people.get").iter().map(|p| p["person"].as_str().unwrap().to_owned()).collect();
    assert!(asked.iter().all(|id| !id.contains("discord:")), "people.get only finds bare ids: {asked:?}");
    let shown = real::shown_text(&parts());
    let decoration = fake.decorate(&room, &real::message_id(real::MESSAGE), "Alice", &shown, false);
    let pictures = decoration["pictures"].as_array().expect("pictures");
    assert_eq!(pictures[0]["mention"], real::BOB, "{decoration}");
    assert_eq!(pictures[0]["src"], "https://cdn.discordapp.com/avatars/1206166457415639042/b.png?size=32");
}

#[test]
fn a_row_loaded_before_the_plugin_is_read_from_its_discord_text() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let mut fake = fake().start();
    let request = real::decorate_request(&room, real::MESSAGE, real::ALICE, "Alice", &parts());
    let decoration = fake.decorate_request(request.clone());
    assert!(fake.called_with("messages.get").is_empty(), "the request has Discord's text");
    // The answer lands for the next draw of the row.
    let decoration = if decoration.is_null() { fake.decorate_request(request) } else { decoration };
    let pictures = decoration["pictures"].as_array().expect("pictures");
    assert_eq!(pictures[0]["mention"], real::BOB, "{decoration}");
}

#[test]
fn my_own_mentions_follow_the_setting() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let mut fake = fake().setting("own", json!(false)).start();
    let live = real::message(&room, real::MESSAGE, real::ALICE, "Alice", &parts());
    fake.event("message_create", Some(&room), Some(real::ALICE), false, live);
    let decoration = fake.decorate(&room, &real::message_id(real::MESSAGE), "Alice", &real::shown_text(&parts()), false);
    let mentions: Vec<_> = decoration["pictures"].as_array().unwrap().iter().map(|p| p["mention"].as_str().unwrap().to_owned()).collect();
    assert_eq!(mentions, [real::BOB], "my own avatar is off: {decoration}");
    fake.change(json!({ "own": true }));
    let decoration = fake.decorate(&room, &real::message_id(real::MESSAGE), "Alice", &real::shown_text(&parts()), false);
    assert_eq!(decoration["pictures"].as_array().unwrap().len(), 2);
}
