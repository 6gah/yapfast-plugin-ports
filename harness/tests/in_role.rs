//! In Role in the helper: a role's, a server's and a message's menu and
//! /inrole open a dialog of who in the open member list has the role.
use ports_harness::{Fake, ok, words};
use serde_json::json;

fn fake() -> Fake {
    Fake::new("in-role")
        .answer("rooms.selected", |_| ok(json!({ "id": "discord:1001:2001", "name": "general", "network": "discord", "server": "1001" })))
        .answer("servers.details", |_| ok(json!({ "roles": [
            { "id": "201", "name": "Members", "position": 1, "permissions": "0", "mentionable": false, "managed": false },
            { "id": "202", "name": "Moderator", "colour": 0x3498db, "position": 5, "permissions": "0", "mentionable": true, "managed": false }
        ], "emojis": [], "stickers": [] })))
        .answer("people.members", |_| ok(json!([
            { "id": "100", "name": "Ada", "roles": ["202", "201"], "presence": "online" },
            { "id": "101", "name": "Bob", "roles": ["201"], "presence": "offline" },
            { "id": "102", "name": "Robo", "bot": true, "roles": ["201"] }
        ])))
        .answer("messages.get", |_| ok(json!({ "id": "d:9", "room": "discord:1001:2001", "body": "ping @Moderator and @Members", "body_raw": "ping <@&202> and <@&201>", "at": 1,
            "author": { "id": "100", "name": "Ada" } })))
        .start()
}

#[test]
fn who_has_a_role() {
    let mut fake = fake();
    fake.menu("members", "1001:202");
    assert_eq!(fake.last("servers.details")["server"], "1001");
    let shown = words(&fake.slots["dialog"]);
    assert!(shown.contains("Members of role") && shown.contains("@Moderator") && shown.contains("Ada") && !shown.contains("Bob"), "{shown}");
    assert!(fake.slots["dialog"].to_string().contains("a part at a time"), "the warning, in the title's tooltip");
    assert!(!shown.contains("a part at a time"), "not as a paragraph under a list that was found: {shown}");
    assert!(fake.slots["dialog"].to_string().contains("\"id\":\"open.100\""), "a row for her, with her id");
    fake.keep_drawings("in-role");

    // A name opens that person's profile, in the role's server.
    fake.click("dialog", "open.100", "discord:1001:2001");
    assert_eq!(fake.last("ui.open_profile"), json!({ "person": "100", "server": "1001" }));

    fake.set_widget("dialog", "pick", "Members", "discord:1001:2001");
    let shown = words(&fake.slots["dialog"]);
    assert!(shown.contains("Ada") && shown.contains("Bob") && shown.contains("Robo"), "{shown}");
    fake.set_widget("dialog", "search", "bo", "discord:1001:2001");
    let shown = words(&fake.slots["dialog"]);
    assert!(shown.contains("Bob") && shown.contains("Robo") && !shown.contains("Ada"), "{shown}");
    fake.click("dialog", "copy-mentions", "discord:1001:2001");
    assert_eq!(fake.last("clipboard.write")["text"], "<@101> <@102>");
    fake.click("dialog", "insert", "discord:1001:2001");
    assert_eq!(fake.last("composer.insert"), json!({ "room": "discord:1001:2001", "text": "<@101> <@102> " }));

    fake.change(json!({ "bots": false, "offline": false }));
    fake.set_widget("dialog", "search", "", "discord:1001:2001");
    let shown = words(&fake.slots["dialog"]);
    assert!(shown.contains("Ada") && !shown.contains("Bob") && !shown.contains("Robo"), "{shown}");
    fake.assert_clean();
}

#[test]
fn the_command_the_server_and_a_message() {
    let mut fake = fake();
    assert_eq!(fake.command_in("inrole", json!({ "role": "mod" }), "discord:1001:2001"), json!("none"));
    assert!(words(&fake.slots["dialog"]).contains("@Moderator"));
    fake.command_in("inrole", json!({ "role": "nobody" }), "discord:1001:2001");
    assert!(words(&fake.slots["dialog"]).contains("No role is called"));
    let outcome = fake.command_in("inrole", json!({}), "discord:@me:5");
    assert!(outcome.to_string().contains("Make sure that you are in a server."), "{outcome}");

    fake.change(json!({ "counts": true }));
    fake.menu("server", "1001");
    let dialog = fake.slots["dialog"].to_string();
    assert!(dialog.contains("Moderator · 1") && dialog.contains("Members · 3"), "{dialog}");

    fake.menu("message", "d:9");
    assert_eq!(fake.last("messages.get")["message"], "d:9");
    assert!(words(&fake.slots["dialog"]).contains("@Moderator"));
    fake.assert_clean();
}

#[test]
fn a_role_of_another_server_than_the_open_one() {
    // The menu names the role's server, so the open one doesn't matter.
    let mut fake = fake();
    fake.menu("members", "1002:202");
    assert_eq!(fake.last("servers.details")["server"], "1002");
    assert!(words(&fake.slots["dialog"]).contains("Open one of this server's channels"), "{}", words(&fake.slots["dialog"]));
    fake.assert_clean();
}
