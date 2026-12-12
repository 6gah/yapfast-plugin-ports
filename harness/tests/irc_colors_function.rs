//! IRC Colors with real shapes: identity `person` is the bare snowflake, `server` bare or null.
//! The colour must be the same whether or not the id carries `discord:` (Vencord hashes the snowflake).
use ports_harness::real;
use ports_harness::{Fake, ok};
use serde_json::json;

#[test]
fn the_colour_is_made_from_the_snowflake_in_either_shape() {
    let mut fake = Fake::new("irc-colors").start();
    let bare = fake.identity(real::ALICE, Some(real::GUILD), "Alice");
    let prefixed = fake.identity(&real::person_id(real::ALICE), Some(real::GUILD), "Alice");
    assert!(bare["name_colour"].as_u64().unwrap() > 0);
    assert_eq!(bare, prefixed);
    assert_ne!(bare, fake.identity(real::BOB, Some(real::GUILD), "Bob"));
}

#[test]
fn only_dms_and_only_uncoloured_use_bare_server_ids() {
    let mut fake = Fake::new("irc-colors")
        .answer("people.member", |p| {
            assert_eq!(p["server"], real::GUILD, "people.member takes the bare server");
            if p["person"] == real::BOB { ok(json!({ "id": real::BOB, "name": "bob", "roles": ["1"], "colour": 0xff0000 })) } else { ok(json!({ "id": real::ALICE, "name": "a", "roles": [] })) }
        })
        .start();
    fake.change(json!({ "only_uncoloured": true }));
    assert!(fake.identity(real::BOB, Some(real::GUILD), "Bob").is_null(), "role colour stays");
    assert!(!fake.identity(real::ALICE, Some(real::GUILD), "Alice").is_null());
    fake.change(json!({ "only_uncoloured": false, "only_dms": true }));
    assert!(fake.identity(real::ALICE, Some(real::GUILD), "Alice").is_null());
    assert!(!fake.identity(real::ALICE, None, "Alice").is_null());
}
