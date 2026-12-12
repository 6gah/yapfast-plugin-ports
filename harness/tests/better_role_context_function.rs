//! Better Role Context with the real host's shapes: role menu `<guild>:<role>`
//! (or a bare role), what is copied is Discord's own `<@&id>` / id / colour.
use ports_harness::real;
use ports_harness::{Fake, ok};
use serde_json::json;

fn fake() -> Fake {
    let room = real::room(real::GUILD, real::CHANNEL);
    let view = real::room_view(&room, "general");
    Fake::new("better-role-context")
        .answer("rooms.selected", move |_| ok(view.clone()))
        .answer("servers.details", |_| ok(json!({ "permissions": "268435456", "roles": [
            { "id": real::ROLE, "name": "Mods", "colour": 0x3498db, "position": 5, "permissions": "0", "mentionable": true, "managed": false }
        ], "emojis": [], "stickers": [] })))
        .answer("servers.list", |_| ok(json!([{ "id": real::GUILD, "name": "Den" }])))
        .answer("people.members", |_| ok(json!([
            { "id": real::ALICE, "name": "Alice", "roles": [real::ROLE] },
            { "id": real::BOB, "name": "Bob", "roles": [] },
        ])))
        .start()
}

#[test]
fn copies_and_edit_use_snowflakes() {
    let mut fake = fake();
    let target = real::menu_role(Some(real::GUILD), real::ROLE);
    fake.menu("copy-id", &target);
    assert_eq!(fake.last("servers.details")["server"], real::GUILD);
    assert_eq!(fake.last("clipboard.write")["text"], real::ROLE);
    fake.menu("copy-mention", &target);
    assert_eq!(fake.last("clipboard.write")["text"], format!("<@&{}>", real::ROLE));
    fake.menu("copy-colour", &target);
    assert_eq!(fake.last("clipboard.write")["text"], "#3498db");
    fake.menu("edit", &target);
    assert_eq!(fake.last("ui.open_role_settings"), json!({ "server": real::GUILD, "role": real::ROLE }));
    // @everyone's mention is the word, not the server id.
    fake.menu("copy-mention", &format!("{}:{}", real::GUILD, real::GUILD));
    assert_eq!(fake.last("clipboard.write")["text"], "@everyone");
}

#[test]
fn a_bare_role_is_looked_for_in_the_open_server() {
    let mut fake = fake();
    fake.menu("copy-mention", &real::menu_role(None, real::ROLE));
    assert_eq!(fake.last("servers.details")["server"], real::GUILD);
    assert_eq!(fake.last("clipboard.write")["text"], format!("<@&{}>", real::ROLE));
}

#[test]
fn members_open_profiles_by_snowflake() {
    let mut fake = fake();
    fake.menu("members", &real::menu_role(Some(real::GUILD), real::ROLE));
    let shown = fake.slots["dialog"].to_string();
    assert!(shown.contains("Alice") && !shown.contains("Bob"), "{shown}");
    fake.click("dialog", &format!("open.{}", real::ALICE), "");
    assert_eq!(fake.last("ui.open_profile"), json!({ "person": real::ALICE, "server": real::GUILD }));
}
