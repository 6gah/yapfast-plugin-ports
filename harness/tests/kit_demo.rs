//! The kit's settings pieces in the helper, through its test-only demo plugin
//! (kit/demo; build it with kit/demo/build.sh): a sectioned form, a colour
//! written with settings.set, values migrated once, two people lists picked by
//! name with avatars (one also from a user menu), a role list and a second
//! list of servers. Late answers only redraw.
use ports_harness::{Fake, message, ok, pending, person};
use serde_json::{Value, json};

const BOB: &str = "https://cdn.discordapp.com/avatars/2/b.png";
const CATS: &str = "https://cdn.discordapp.com/icons/s1/a.png";

fn details() -> Value {
    json!({ "permissions": "0", "emojis": [], "stickers": [], "roles": [
        { "id": "s1", "name": "@everyone", "position": 0, "permissions": "0", "mentionable": false, "managed": false },
        { "id": "r1", "name": "Members", "position": 1, "permissions": "0", "mentionable": false, "managed": false },
        { "id": "r2", "name": "Moderator", "colour": 0x3498db, "position": 5, "permissions": "0", "mentionable": true, "managed": false }
    ] })
}

fn start(stored: Option<Value>) -> Fake {
    let mut fake = Fake::new("../kit/demo")
        .setting("old_tint", json!("#ABC"))
        .answer("account.me", |_| ok(json!({ "id": "1", "name": "Me", "username": "me", "trusted": true })))
        .answer("people.friends", |_| pending("later"))
        .answer("people.members", |_| ok(json!([{ "id": "3", "name": "ann", "display_name": "Ann" }])))
        .answer("people.get", |payload| match payload["person"].as_str() {
            Some("13") => ok(person("13", "Zed", Some("https://cdn.discordapp.com/avatars/13/z.png"))),
            _ => ok(Value::Null),
        })
        .answer("rooms.list", |_| ok(json!([{ "id": "discord:s1:c1", "name": "general", "network": "discord", "server": "s1" }])))
        .answer("servers.list", |_| ok(json!([{ "id": "s1", "name": "Cats", "muted": false, "icon": CATS }, { "id": "s2", "name": "Dogs", "muted": false }])))
        .answer("servers.details", |_| pending("later"));
    match stored {
        Some(Value::Object(stored)) => {
            for (key, value) in stored {
                fake = fake.stored(&key, value);
            }
        }
        _ => fake = fake.stored("ignored_ids", json!("11, 12")),
    }
    fake.start()
}

fn page(fake: &Fake) -> String {
    fake.slots["settings.page"].to_string()
}

#[test]
fn every_piece_on_one_page() {
    let mut fake = start(None);
    assert!(fake.refusals.is_empty() && fake.faults.is_empty(), "{:?} {:?}", fake.refusals, fake.faults);

    // Migrated once: the old colour into the setting, typed ids into the list.
    assert_eq!(fake.called_with("settings.set"), [json!({ "key": "tint", "value": "#aabbcc" })]);
    assert_eq!(fake.storage["kit.migrated.old_tint.tint"], json!(true));
    assert_eq!(fake.storage["ignored"], json!({ "allow": false, "people": [{ "id": "11", "name": "User 11" }, { "id": "12", "name": "User 12" }] }));

    // The sections: each caption right over its form, the colour at a row's end.
    let tree = &fake.slots["settings.page"];
    let rows = tree["rows"].as_array().unwrap();
    let at = |kind: &str, text: &str| rows.iter().position(|row| row["cells"][0]["kind"] == kind && (text.is_empty() || row["cells"][0]["text"] == text)).unwrap();
    assert_eq!(rows[at("caption", "General") + 1]["cells"][0], json!({ "kind": "settings_form", "options": ["first", "style"] }));
    assert_eq!(rows[at("caption", "Advanced") + 1]["cells"][0], json!({ "kind": "settings_form", "options": ["delay"] }));
    let look = &rows[at("caption", "Look") + 1]["cells"][0];
    assert_eq!(look["kind"], "setting");
    assert_eq!(look["cells"][0], json!({ "kind": "color", "id": "tint", "value": "#aabbcc" }), "the moved colour, kept at once");

    // People: you and the open conversation's members now, friends later.
    let text = page(&fake);
    assert!(text.contains("Ignored users · 2") && text.contains("ignored.remove.1") && !text.contains("ignored.mode"), "{text}");
    assert!(text.contains("notify.mode") && text.contains("Only these") && text.contains("\"Ann\"") && text.contains("\"Me\""), "{text}");
    assert_eq!(fake.waiting("people.friends").len(), 2, "each list asks once");
    fake.finish("people.friends", ok(json!([{ "id": "2", "name": "Bob", "username": "bob", "avatar": BOB }])));
    fake.finish("people.friends", ok(json!([{ "id": "2", "name": "Bob", "username": "bob", "avatar": BOB }])));
    assert_eq!(fake.called_with("people.friends").len(), 2, "a late answer only redraws");
    assert!(page(&fake).contains(BOB), "Bob's avatar on the picker");

    // Notify only for Bob, picked by name.
    fake.set_widget("settings.page", "notify.pick", "Bob", "");
    fake.click("settings.page", "notify.add", "");
    assert_eq!(fake.storage["notify"], json!({ "allow": true, "people": [{ "id": "2", "name": "Bob", "avatar": BOB, "username": "bob" }] }));
    let text = page(&fake);
    assert!(text.contains("@bob") && text.contains("notify.remove.0"), "{text}");

    // Someone who writes is offered from then on; a user menu adds by name.
    fake.event("message_create", Some("discord:s1:c1"), Some("7"), false,
        message("discord:s1:c1", "m1", person("7", "cat", Some("https://cdn.discordapp.com/avatars/7/c.png")), "hi", "hi"));
    fake.click("settings.page", "#opened", "");
    assert!(page(&fake).contains("\"cat\""), "{}", page(&fake));
    fake.menu("ignore", "13");
    assert_eq!(fake.storage["ignored"]["people"][2], json!({ "id": "13", "name": "Zed", "avatar": "https://cdn.discordapp.com/avatars/13/z.png" }));
    fake.menu("ignore", "13");
    assert_eq!(fake.storage["ignored"]["people"].as_array().unwrap().len(), 3, "listed once");
    fake.click("settings.page", "ignored.remove.0", "");
    assert_eq!(fake.storage["ignored"]["people"][0]["id"], "12");

    // Roles: a server picked by name, its roles asked for once, late.
    assert!(fake.called_with("servers.details").is_empty(), "nothing asked before a server is picked");
    fake.set_widget("settings.page", "roles.server", "Cats", "");
    assert_eq!(fake.called_with("servers.details"), [json!({ "server": "s1" })]);
    assert!(page(&fake).contains("Reading the server's roles"));
    fake.finish("servers.details", ok(details()));
    let text = page(&fake);
    assert!(text.contains("roles.pick") && text.contains("Moderator") && !text.contains("@everyone"), "{text}");
    fake.click("settings.page", "roles.add", "");
    assert_eq!(fake.storage["roles"]["roles"][0], json!({ "server": "s1", "server_name": "Cats", "id": "r2", "name": "Moderator", "colour": 0x3498db }));
    assert!(page(&fake).contains("Cats · #3498db") && page(&fake).contains(CATS));
    fake.set_widget("settings.page", "roles.server", "Dogs", "");
    fake.set_widget("settings.page", "roles.server", "Cats", "");
    assert_eq!(fake.called_with("servers.details").len(), 2, "Dogs asked once, Cats kept");

    // A second list of servers beside the others, under its own key.
    let text = page(&fake);
    assert!(text.contains("Always in these servers") && text.contains("always.pick.servers") && !text.contains("always.mode"), "{text}");
    fake.set_widget("settings.page", "always.pick.servers", "Dogs", "");
    fake.click("settings.page", "always.add.servers", "");
    assert_eq!(fake.storage["always"], json!({ "allow": true, "servers": [{ "id": "s2", "name": "Dogs" }], "channels": [] }));

    // The colour: half-typed codes aren't kept, a whole one is.
    fake.clear();
    fake.set_widget("settings.page", "tint", "#12", "");
    assert!(fake.called_with("settings.set").is_empty());
    fake.set_widget("settings.page", "tint", "#123ABC", "");
    assert_eq!(fake.called_with("settings.set"), [json!({ "key": "tint", "value": "#123abc" })]);
    fake.keep_drawings("kit-demo");
    fake.assert_clean();
}

#[test]
fn a_move_happens_once() {
    let fake = start(Some(json!({
        "kit.migrated.old_tint.tint": true,
        "kit.migrated.ignored_ids.ignored": true,
        "ignored_ids": "99",
    })));
    assert!(fake.called_with("settings.set").is_empty(), "moved before");
    assert!(!fake.storage.contains_key("ignored"));
}
