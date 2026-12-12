//! Pin Icon, function pass: with real room ids (`discord:<guild>:<channel>`, DMs `@me`) a
//! pinned row gets the pin only where the stored scope (bare guild / full room id) allows,
//! and the author is a display name that is never used as an id.
use ports_harness::{Fake, real};
use serde_json::json;

fn room() -> String {
    real::room(real::GUILD, real::CHANNEL)
}

#[test]
fn pinned_rows_get_a_pin_unpinned_do_not() {
    let mut fake = Fake::new("pin-icon").start();
    let pin = fake.decorate_row(&room(), "d:1400000000000000001", "Alice", "hi", false, true, &[]);
    assert_eq!(pin["author"][0]["icon"], "pin", "{pin}");
    assert!(fake.decorate_row(&room(), "d:2", "Alice", "hi", false, false, &[]).is_null());
    // Direct messages count too (no guild to match, scope "everywhere").
    let dm = real::dm_room(real::DM_CHANNEL);
    assert!(fake.decorate_row(&dm, "d:3", "Alice", "hi", false, true, &[]).get("author").is_some());
    fake.assert_clean();
}

#[test]
fn scope_lists_use_the_bare_guild_and_the_room_id() {
    let scope = json!({ "allow": true, "servers": [{ "id": real::GUILD, "name": "S" }], "channels": [] });
    let mut fake = Fake::new("pin-icon").stored("scope", scope).start();
    assert!(fake.decorate_row(&room(), "d:1", "Alice", "", false, true, &[]).get("author").is_some(), "the listed server's room");
    assert!(fake.decorate_row(&real::room("1300000000000000099", "5"), "d:2", "Alice", "", false, true, &[]).is_null(), "another server");
    assert!(fake.decorate_row(&real::dm_room(real::DM_CHANNEL), "d:3", "Alice", "", false, true, &[]).is_null(), "a DM is not in a listed server");
    let channel = json!({ "allow": false, "servers": [], "channels": [{ "id": room(), "name": "general" }] });
    let mut fake = Fake::new("pin-icon").stored("scope", channel).start();
    assert!(fake.decorate_row(&room(), "d:1", "Alice", "", false, true, &[]).is_null(), "listed channel is left out");
    assert!(fake.decorate_row(&real::room(real::GUILD, real::THREAD), "d:2", "Alice", "", false, true, &[]).get("author").is_some());
}

#[test]
fn settings_change_the_pin() {
    let mut fake = Fake::new("pin-icon").start();
    fake.change(json!({ "own": false }));
    assert!(fake.decorate_row(&room(), "d:1", "Alice", "", true, true, &[]).is_null(), "own pinned message left alone");
    fake.change(json!({ "own": true, "place": "card", "tooltip": "Pinned!" }));
    let card = fake.decorate_row(&room(), "d:1", "Alice", "", true, true, &[]);
    assert!(card.get("tree").is_some() && card.to_string().contains("Pinned!"), "{card}");
    fake.change(json!({ "place": "author", "icon": "custom", "custom_icon": "PIN", "tooltip": "" }));
    let word = fake.decorate_row(&room(), "d:1", "Alice", "", false, true, &[]);
    assert_eq!(word["author"][0]["text"], "PIN", "{word}");
}
