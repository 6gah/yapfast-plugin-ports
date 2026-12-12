//! In Role with the real host's shapes: roles menu subject `<guild>:<role>`,
//! server menu `discord:<guild>`, bare member ids; what it copies / inserts is
//! Discord's own `<@snowflake>` text.
use ports_harness::real::{self, Part::*};
use ports_harness::{Fake, ok, words};
use serde_json::json;

fn fake() -> Fake {
    let room = real::room(real::GUILD, real::CHANNEL);
    let sent = real::timeline_message(&room, &real::message_id(real::MESSAGE), real::ALICE, "Alice",
        &[Text("ping "), Role { id: real::ROLE, name: "Mods" }]);
    let room_view = real::room_view(&room, "general");
    Fake::new("in-role")
        .answer("rooms.selected", move |_| ok(room_view.clone()))
        .answer("servers.details", |_| ok(json!({ "roles": [
            { "id": real::ROLE, "name": "Mods", "position": 5, "permissions": "0", "mentionable": true, "managed": false },
        ], "emojis": [], "stickers": [] })))
        .answer("people.members", |_| ok(json!([
            { "id": real::ALICE, "name": "Alice", "roles": [real::ROLE], "presence": "online" },
            { "id": real::BOB, "name": "Bob", "roles": [real::ROLE], "presence": "online" },
            { "id": real::ME, "name": "Me", "roles": [], "presence": "online" },
        ])))
        .answer("messages.get", move |_| ok(sent.clone()))
        .start()
}

fn pressed(fake: &mut Fake, button: &str) -> String {
    let room = real::room(real::GUILD, real::CHANNEL);
    fake.click("dialog", button, &room);
    fake.last(if button == "insert" { "composer.insert" } else { "clipboard.write" })["text"].as_str().unwrap().to_owned()
}

#[test]
fn the_role_menu_lists_and_copies_snowflakes() {
    let mut fake = fake();
    fake.menu("members", &real::menu_role(Some(real::GUILD), real::ROLE));
    assert_eq!(fake.last("servers.details")["server"], real::GUILD);
    let shown = words(&fake.slots["dialog"]);
    assert!(shown.contains("Alice") && shown.contains("Bob") && !shown.contains("Me ") , "{shown}");
    assert_eq!(pressed(&mut fake, "copy-mentions"), format!("<@{}> <@{}>", real::ALICE, real::BOB));
    assert_eq!(pressed(&mut fake, "copy-ids"), format!("{}\n{}", real::ALICE, real::BOB));
    let inserted = pressed(&mut fake, "insert");
    assert_eq!(inserted, format!("<@{}> <@{}> ", real::ALICE, real::BOB));
    assert_eq!(fake.last("composer.insert")["room"], real::room(real::GUILD, real::CHANNEL));
    // A name opens the person's profile with the bare ids.
    fake.click("dialog", &format!("open.{}", real::BOB), "");
    assert_eq!(fake.last("ui.open_profile"), json!({ "person": real::BOB, "server": real::GUILD }));
}

#[test]
fn a_bare_role_target_uses_the_open_server() {
    let mut fake = fake();
    fake.menu("members", real::ROLE);
    assert_eq!(fake.last("servers.details")["server"], real::GUILD);
    assert!(words(&fake.slots["dialog"]).contains("Alice"));
}

#[test]
fn the_server_menu_target_is_prefixed() {
    let mut fake = fake();
    fake.menu("server", &real::menu_server(real::GUILD));
    assert_eq!(fake.last("servers.details")["server"], real::GUILD);
    // @everyone is the server's own id: everyone in the list.
    fake.set_widget("dialog", "pick", "@everyone", "");
    let shown = words(&fake.slots["dialog"]);
    assert!(shown.contains("Alice") && shown.contains("Bob") && shown.contains("Me"), "{shown}");
    assert_eq!(pressed(&mut fake, "copy-ids").lines().count(), 3);
}

#[test]
fn a_message_menu_finds_the_roles_it_mentions() {
    let mut fake = fake();
    fake.menu("message", &real::menu_message(real::MESSAGE));
    assert_eq!(fake.last("messages.get")["message"], real::message_id(real::MESSAGE));
    let shown = words(&fake.slots["dialog"]);
    assert!(shown.contains("Members of role @Mods") && shown.contains("Alice"), "{shown}");
}

#[test]
fn the_command_in_a_server_room_and_a_dm() {
    let mut fake = fake();
    fake.command_in("inrole", json!({ "role": "<@&1300000000000000005>" }), &real::room(real::GUILD, real::CHANNEL));
    assert!(words(&fake.slots["dialog"]).contains("Members of role @Mods"));
    let out = fake.command_in("inrole", json!({ "role": "mods" }), &real::dm_room(real::DM_CHANNEL));
    assert!(out.to_string().contains("in a server"), "{out}");
}
