//! I Remember You with real shapes: authors of live messages are bare, servers of rooms are bare
//! and match `servers.list`; copied ids are snowflakes; nothing shows a prefixed id.
use ports_harness::real::{self, Part::*};
use ports_harness::{Fake, ok, words};
use serde_json::json;

fn start() -> Fake {
    Fake::new("i-remember-you")
        .answer("servers.list", |_| ok(json!([{ "id": real::GUILD, "name": "The Hangout", "muted_channels": [] }])))
        .start()
}

fn said(fake: &mut Fake, room: &str, author: &str, name: &str) {
    let view = real::message(room, real::MESSAGE, author, name, &[Text("hi "), User { id: real::BOB, name: "Bob" }]);
    fake.event("message_create", Some(room), Some(author), false, view);
}

#[test]
fn people_are_grouped_under_their_server_and_ids_copy_as_snowflakes() {
    let mut fake = start();
    said(&mut fake, &real::room(real::GUILD, real::CHANNEL), real::ALICE, "Alice");
    said(&mut fake, &real::dm_room(real::DM_CHANNEL), real::BOB, "Bob");
    fake.command("remember", json!({}));
    let shown = words(&fake.slots["dialog"]);
    assert!(shown.contains("The Hangout") && shown.contains("Direct Messages") && shown.contains("Alice") && shown.contains("Bob"), "{shown}");
    assert!(!shown.contains("discord:") && !shown.contains("<@"), "{shown}");
    fake.click("dialog", &format!("copy-user.{}", real::ALICE), "");
    assert_eq!(fake.last("clipboard.write"), json!({ "text": real::ALICE }));
    fake.click("dialog", &format!("copy-server.{}", real::GUILD), "");
    assert_eq!(fake.last("clipboard.write"), json!({ "text": real::GUILD }));
    fake.click("dialog", &format!("profile.{}", real::ALICE), "");
    assert_eq!(fake.last("ui.open_profile")["person"], real::ALICE);
}

#[test]
fn own_bots_and_the_dms_only_setting_change_who_is_kept() {
    let mut fake = start();
    let room = real::room(real::GUILD, real::CHANNEL);
    let mut own = real::message(&room, real::MESSAGE, real::ME, "Me", &[Text("x")]);
    own["author"]["own"] = json!(true);
    fake.event("message_create", Some(&room), Some(real::ME), true, own);
    fake.change(json!({ "dms_only": true }));
    said(&mut fake, &room, real::ALICE, "Alice");
    fake.command("remember", json!({}));
    let shown = words(&fake.slots["dialog"]);
    assert!(!shown.contains("Alice") && !shown.contains("Me"), "{shown}");
    fake.change(json!({ "dms_only": false }));
    said(&mut fake, &room, real::ALICE, "Alice");
    fake.command("remember", json!({}));
    assert!(words(&fake.slots["dialog"]).contains("Alice"));
}
