//! Character Counter, function test with real room ids and the real
//! `composer_change` payload `{room, text}` (the text as typed).
use ports_harness::real;
use ports_harness::{Fake, ok, words};
use serde_json::json;

fn typed(fake: &mut Fake, room: &str, text: &str) {
    fake.event("composer_change", Some(room), None, true, json!({ "room": room, "text": text }));
}

#[test]
fn counts_per_room_and_the_settings_change_the_numbers() {
    let mut fake = Fake::new("character-counter").answer("composer.get_draft", |_| ok(json!("hey"))).start();
    let a = real::room(real::GUILD, real::CHANNEL);
    let b = real::dm_room(real::DM_CHANNEL);
    fake.event("room_selected", Some(&a), None, false, json!({}));
    typed(&mut fake, &a, "hello world");
    assert!(words(&fake.slots["composer"]).contains("11/2000"));
    // A draft in another room doesn't change the open room's counter.
    typed(&mut fake, &b, "hey");
    assert!(words(&fake.slots["composer"]).contains("11/2000"));
    fake.event("room_selected", Some(&b), None, false, json!({}));
    assert!(words(&fake.slots["composer"]).contains("3/2000"), "{}", words(&fake.slots["composer"]));
    fake.change(json!({ "count_spaces": false }));
    typed(&mut fake, &b, "a b c");
    assert!(words(&fake.slots["composer"]).contains("3/2000"));
    fake.change(json!({ "plan": "nitro" }));
    assert!(words(&fake.slots["composer"]).contains("/4000"));
    fake.change(json!({ "plan": "custom", "custom_limit": 280, "format": "left" }));
    assert!(words(&fake.slots["composer"]).contains("277 left"), "{}", words(&fake.slots["composer"]));
    fake.assert_clean();
}

/// OPEN: the box holds `@Name` and `:emoji:`, which the host sends as `<@id>`
/// (22 characters) and `<:name:id>`; Discord's 2000 limit counts what is sent.
/// Needs a host draft read that gives the sent form.
#[test]
#[ignore = "counts the typed form, not the wired form (see HOST-BUGS: character-counter)"]
fn a_mention_counts_as_much_as_it_sends() {
    let mut fake = Fake::new("character-counter").start();
    let room = real::room(real::GUILD, real::CHANNEL);
    fake.event("room_selected", Some(&room), None, false, json!({}));
    typed(&mut fake, &room, "@Bob");
    assert!(words(&fake.slots["composer"]).contains("22/2000"), "{}", words(&fake.slots["composer"]));
}
