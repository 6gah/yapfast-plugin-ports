//! Edit Users with the real identity request and menu: person ids are BARE everywhere here
//! (identity `person`, `user` menu target); the answer carries only what was set.
use ports_harness::{Fake, ok, real};
use serde_json::json;

#[test]
fn a_menu_edit_answers_for_the_bare_id_in_every_server_and_the_servers_setting_gates_it() {
    let mut fake = Fake::new("edit-users")
        .answer("people.get", |_| ok(json!({ "id": real::BOB, "name": "bob", "display_name": "Bob", "avatar": "https://cdn.discordapp.com/avatars/b.png" })))
        .start();
    fake.menu("edit", &real::menu_person(real::BOB));
    fake.set_widget("dialog", "name", "Bobby", "");
    fake.set_widget("dialog", "colour", "#00ff00", "");
    fake.set_widget("dialog", "pronouns", "he/him", "");
    fake.set_widget("dialog", "avatar", "https://example.com/a.png", "");
    fake.set_widget("dialog", "banner", "http://example.com/insecure.png", "");
    fake.click("dialog", "save", "");
    assert_eq!(fake.storage["edits"][real::BOB]["name"], "Bobby", "keyed by the bare snowflake");
    let want = json!({ "display_name": "Bobby", "name_colour": 0x00ff00, "avatar": "https://example.com/a.png", "pronouns": "he/him" });
    assert_eq!(fake.identity(real::BOB, None, "bob"), want, "an insecure banner is dropped");
    assert_eq!(fake.identity(real::BOB, Some(real::GUILD), "bob"), want, "in a server (bare guild)");
    // Other people are untouched; Alice's timeline-prefixed id is never what identity gets.
    assert!(fake.identity(real::ALICE, None, "alice").is_null());
    fake.change(json!({ "servers": false }));
    assert!(fake.identity(real::BOB, Some(real::GUILD), "bob").is_null(), "off in servers");
    assert_eq!(fake.identity(real::BOB, None, "bob"), want, "still on in DMs");
    fake.change(json!({ "servers": true, "dms": false }));
    assert!(fake.identity(real::BOB, None, "bob").is_null(), "off in DMs");
    assert_eq!(fake.identity(real::BOB, Some(real::GUILD), "bob"), want, "still on in servers");
}

#[test]
fn people_typed_with_their_id_in_the_old_list_still_match_the_bare_identity() {
    let mut fake = Fake::new("edit-users").setting("people", json!([{ "id": real::ALICE, "name": "Countess", "colour": "", "avatar": "", "banner": "", "pronouns": "" }])).start();
    assert_eq!(fake.identity(real::ALICE, None, "alice"), json!({ "display_name": "Countess" }));
}

#[test]
fn reset_removes_the_edit() {
    let mut fake = Fake::new("edit-users").setting("people", json!([{ "id": real::ALICE, "name": "Countess", "colour": "", "avatar": "", "banner": "", "pronouns": "" }])).start();
    fake.menu("edit", real::ALICE);
    fake.click("dialog", "reset", "");
    assert!(fake.identity(real::ALICE, None, "alice").is_null());
}
