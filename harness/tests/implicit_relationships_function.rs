//! Implicit Relationships with the real shapes: Discord's affinity list names people by their bare
//! snowflake; `people.get` finds bare ids only; Copy user ID must put the snowflake on the clipboard.
use ports_harness::real;
use ports_harness::{Fake, ok, words};
use serde_json::json;

fn start() -> Fake {
    Fake::new("implicit-relationships")
        .answer("people.get", |p| {
            // Real host: only bare ids are found.
            if p["person"] == real::ALICE { ok(json!({ "id": real::ALICE, "name": "alice", "display_name": "Alice", "avatar": "https://cdn.discordapp.com/avatars/1/a.webp" })) } else { ok(json!(null)) }
        })
        .start()
}

fn affinities() -> serde_json::Value {
    ok(json!({ "users": [
        { "person": real::BOB, "affinity": 0.3, "is_friend": false, "communication_probability": 0.3, "dm_probability": 0.9, "vc_probability": 0.1, "server_message_probability": 0.2 },
        { "person": real::ALICE, "affinity": 0.8, "is_friend": false, "communication_probability": 0.8, "dm_probability": 0.2, "vc_probability": 0.9, "server_message_probability": 0.5 },
        { "person": real::ME, "affinity": 0.9, "is_friend": true, "communication_probability": 0.9 },
    ] }))
}

#[test]
fn names_come_from_bare_ids_and_the_buttons_hand_over_the_snowflake() {
    let mut fake = start();
    fake.menu("open", "");
    fake.finish("relationships.affinities", affinities());
    let asked: Vec<_> = fake.called_with("people.get");
    assert!(asked.iter().all(|a| !a["person"].as_str().unwrap().contains(':')), "{asked:?}");
    let shown = words(&fake.slots["dialog"]);
    assert!(shown.contains("Alice") && shown.find("Alice").unwrap() < shown.find("Unknown user").unwrap(), "{shown}");
    assert!(!shown.contains("discord:") && !shown.contains(real::ALICE), "no id in the text: {shown}");
    fake.click("dialog", "copy.0", "");
    assert_eq!(fake.last("clipboard.write"), json!({ "text": real::ALICE }));
    fake.click("dialog", "profile.1", "");
    assert_eq!(fake.last("ui.open_profile"), json!({ "person": real::BOB }));
}

#[test]
fn each_setting_changes_the_list() {
    let mut fake = start();
    fake.menu("open", "");
    fake.finish("relationships.affinities", affinities());
    // friends off (default): the friend is not listed; on: they are
    assert!(words(&fake.slots["dialog"]).contains("Implicit : 2"));
    fake.change(json!({ "friends": true, "sort": "dm" }));
    fake.menu("open", "");
    fake.finish("relationships.affinities", affinities());
    assert!(words(&fake.slots["dialog"]).contains("Implicit : 3"), "{}", words(&fake.slots["dialog"]));
    fake.change(json!({ "friends": false, "sort": "dm" }));
    fake.menu("open", "");
    fake.finish("relationships.affinities", affinities());
    fake.click("dialog", "copy.0", "");
    assert_eq!(fake.last("clipboard.write"), json!({ "text": real::BOB }), "dm sort puts Bob (0.9) before Alice (0.2)");
}
