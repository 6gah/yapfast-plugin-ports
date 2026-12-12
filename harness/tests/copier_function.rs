//! Copier, driven with the shapes the real host hands it: what each row copies
//! is what Discord (or the person) can use, never a Yapfast id.
use ports_harness::real::{self, Part::*};
use ports_harness::{Fake, ok};
use serde_json::{Value, json};

/// Presses every row of the open list and returns what each copied.
fn copied(fake: &mut Fake) -> Vec<String> {
    let mut out = Vec::new();
    for i in 0..12 {
        if !fake.slots["dialog"].to_string().contains(&format!("\"c{i}\"")) {
            break;
        }
        fake.clear();
        fake.click("dialog", &format!("c{i}"), "");
        out.push(fake.last("clipboard.write")["text"].as_str().unwrap().to_owned());
    }
    out
}

fn no_internal(texts: &[String]) {
    for text in texts {
        assert!(!text.contains("discord:") && !text.contains("d:1") && !text.contains("@me/"), "an internal id reached the clipboard: {text}");
    }
}

#[test]
fn a_message_on_screen_copies_the_authors_snowflake() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let parts = [Text("hi "), User { id: real::BOB, name: "Bob" }];
    let shown = real::timeline_message(&room, &real::message_id(real::MESSAGE), real::ALICE, "Alice", &parts);
    let mut fake = Fake::new("copier").answer("messages.get", move |_| ok(shown.clone())).start();
    fake.event("room_selected", Some(&room), None, true, json!({}));
    fake.menu("message", &real::menu_message(real::MESSAGE));
    let texts = copied(&mut fake);
    no_internal(&texts);
    assert!(texts.contains(&real::ALICE.to_owned()), "Author's ID is the bare snowflake: {texts:?}");
    assert!(texts.contains(&format!("<@{}>", real::ALICE)), "Author's mention: {texts:?}");
    // The quote is Discord's text (the mention put back), not `@Bob`.
    assert!(texts.contains(&format!("> hi <@{}>", real::BOB)), "{texts:?}");
    // The custom format fills $authorId / $authorMention the same way.
    fake.change(json!({ "message_custom": "$authorId $authorMention" }));
    fake.menu("message", &real::menu_message(real::MESSAGE));
    fake.click("dialog", "custom", "");
    assert_eq!(fake.last("clipboard.write")["text"], format!("{} <@{}>", real::ALICE, real::ALICE));
    fake.assert_clean();
}

#[test]
fn a_live_message_in_another_room_gives_the_same() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let live = real::message(&room, real::MESSAGE, real::ALICE, "Alice", &[Text("yo")]);
    let mut fake = Fake::new("copier").answer("messages.get", move |_| ok(live.clone())).start();
    fake.event("room_selected", Some(&room), None, true, json!({}));
    fake.menu("message", &real::menu_message(real::MESSAGE));
    let texts = copied(&mut fake);
    no_internal(&texts);
    assert!(texts.contains(&format!("<@{}>", real::ALICE)), "{texts:?}");
}

#[test]
fn canary_links_use_real_ids() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let dm = real::dm_room(real::DM_CHANNEL);
    let mut fake = Fake::new("copier").setting("site", json!("canary.discord.com")).start();
    fake.event("room_selected", Some(&room), None, true, json!({}));
    fake.menu("message", &real::menu_message(real::MESSAGE));
    let texts = copied(&mut fake);
    assert!(texts.contains(&format!("https://canary.discord.com/channels/{}/{}/{}", real::GUILD, real::CHANNEL, real::MESSAGE)), "{texts:?}");
    fake.event("room_selected", Some(&dm), None, true, json!({}));
    fake.menu("message", &real::menu_message(real::MESSAGE));
    let texts = copied(&mut fake);
    assert!(texts.contains(&format!("https://canary.discord.com/channels/@me/{}/{}", real::DM_CHANNEL, real::MESSAGE)), "{texts:?}");
    fake.menu("channel", &room);
    let texts = copied(&mut fake);
    assert!(texts.contains(&format!("<#{}>", real::CHANNEL)));
    assert!(texts.contains(&format!("https://canary.discord.com/channels/{}/{}", real::GUILD, real::CHANNEL)), "{texts:?}");
    // The server menu's target is `discord:<guild>`, servers.list ids are bare.
    fake.menu("server", &real::menu_server(real::GUILD));
    let texts = copied(&mut fake);
    assert!(texts.contains(&format!("https://canary.discord.com/channels/{}", real::GUILD)), "{texts:?}");
}

#[test]
fn the_server_menu_target_finds_the_server_in_the_list() {
    let mut fake = Fake::new("copier")
        .answer("servers.list", |_| ok(json!([{ "id": real::GUILD, "name": "Den" }])))
        .start();
    fake.menu("server", &real::menu_server(real::GUILD));
    let shown = fake.slots["dialog"].to_string();
    assert!(shown.contains("Den"), "the server name never arrived (prefixed target vs bare list id): {shown}");
}

#[test]
fn a_person_and_a_role() {
    let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::<Value>::new()));
    let log = seen.clone();
    let mut fake = Fake::new("copier")
        .answer("people.get", move |payload| {
            log.borrow_mut().push(payload.clone());
            if payload["person"] == real::BOB { ok(json!({ "id": real::BOB, "name": "bob", "display_name": "Bob" })) } else { ok(Value::Null) }
        })
        .answer("servers.details", |_| ok(json!({ "roles": [{ "id": real::ROLE, "name": "Mod", "colour": "#ff8800", "position": 3 }] })))
        .start();
    fake.menu("user", &real::menu_person(real::BOB));
    let texts = copied(&mut fake);
    no_internal(&texts);
    assert!(texts.contains(&format!("<@{}>", real::BOB)) && texts.contains(&"Bob".to_owned()), "{texts:?}");
    assert_eq!(seen.borrow()[0]["person"], real::BOB, "people.get only finds bare ids");
    fake.event("room_selected", Some(&real::room(real::GUILD, real::CHANNEL)), None, true, json!({}));
    fake.menu("role", &real::menu_role(Some(real::GUILD), real::ROLE));
    assert_eq!(fake.last("servers.details")["server"], real::GUILD);
    let texts = copied(&mut fake);
    assert_eq!(texts[..2], [real::ROLE.to_owned(), format!("<@&{}>", real::ROLE)]);
    fake.menu("role", real::ROLE);
    assert_eq!(copied(&mut fake)[1], format!("<@&{}>", real::ROLE));
}

#[test]
fn the_hover_button_copies_the_raw_text() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let parts = [Text("hey "), User { id: real::BOB, name: "Bob" }];
    let shown = real::timeline_message(&room, &real::message_id(real::MESSAGE), real::ALICE, "Alice", &parts);
    let mut fake = Fake::new("copier").answer("messages.get", move |_| ok(shown.clone())).start();
    fake.event("room_selected", Some(&room), None, true, json!({}));
    fake.click("message.actions", "raw", &real::message_id(real::MESSAGE));
    assert_eq!(fake.last("messages.get")["message"], real::message_id(real::MESSAGE));
    assert_eq!(fake.last("clipboard.write")["text"], format!("hey <@{}>", real::BOB));
}
