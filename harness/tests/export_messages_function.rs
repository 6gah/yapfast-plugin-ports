//! Export messages with the real shapes: timeline messages (`discord:<id>` authors, `d:`/`n:`
//! row ids, rendered bodies), the room the plugin may never have been told, and the host's
//! `files.save` name rule (no `:` in a file name).
use ports_harness::{Fake, ok, real::{self, Part::*}};
use serde_json::{Value, json};

fn room() -> String {
    real::room(real::GUILD, real::CHANNEL)
}

fn open_room() -> Value {
    ok(real::room_view(&room(), "general"))
}

fn page() -> Value {
    let parts = [Text("hi "), User { id: real::BOB, name: "Bob" }, Text(" :wave:")];
    ok(json!([
        real::timeline_message(&room(), &real::message_id(real::MESSAGE), real::ALICE, "Alice", &parts),
        real::timeline_message(&room(), &real::sent_row_id("1400000000000000777"), real::ME, "Me", &[Text("mine")]),
    ]))
}

#[test]
fn ids_in_the_file_are_discord_snowflakes_never_yapfast_ids() {
    let mut fake = Fake::new("export-messages").setting("ids", json!(true)).setting("format", json!("json")).answer("messages.history", |_| page()).start();
    fake.command_in("export-messages", json!({ "count": 50 }), &room());
    let saved = fake.last("files.save");
    let file = saved["text"].as_str().unwrap();
    assert!(!file.contains("discord:") && !file.contains("\"d:") && !file.contains("n:1"), "{file}");
    let items: Value = serde_json::from_str(file).unwrap();
    assert_eq!(items[0]["author_id"], real::ALICE);
    assert_eq!(items[0]["id"], real::MESSAGE);
    // An own row id is a nonce, not a message id: no id is claimed for it.
    assert!(items[1].get("id").is_none_or(|id| id.is_null() || id == ""), "{}", items[1]);
    assert_eq!(items[1]["author_id"], real::ME);
    let text = Fake::new("export-messages").setting("ids", json!(true)).answer("messages.history", |_| page()).start();
    drop(text);
    // Text and markdown tags too.
    for format in ["text", "markdown"] {
        let mut fake = Fake::new("export-messages").setting("ids", json!(true)).setting("format", json!(format)).answer("messages.history", |_| page()).start();
        fake.command_in("export-messages", json!({}), &room());
        let file = fake.last("files.save")["text"].as_str().unwrap().to_owned();
        assert!(!file.contains("discord:") && !file.contains(" d:") && !file.contains("[d:") && !file.contains("/ d:") && !file.contains("n:1"), "{file}");
        assert!(file.contains(&format!("[{} / {}]", real::ALICE, real::MESSAGE)), "{file}");
    }
}

#[test]
fn the_menu_exports_one_message_into_a_name_the_host_accepts() {
    let mut fake = Fake::new("export-messages")
        .answer("rooms.selected", |_| open_room())
        .answer("messages.get", |_| ok(real::timeline_message(&real::room(real::GUILD, real::CHANNEL), "d:1400000000000000001", real::ALICE, "Alice", &[Text("hello")])))
        .start();
    // No room_selected was ever seen: the menu must still find the open room.
    fake.menu("export", &real::menu_message(real::MESSAGE));
    assert_eq!(fake.last("messages.get"), json!({ "room": room(), "message": "d:1400000000000000001" }));
    let saved = fake.last("files.save");
    let name = saved["name"].as_str().unwrap();
    assert!(!name.contains([':', '/', '\\']), "{name}");
    assert!(name.starts_with("message-1400000000000000001-") && name.ends_with(".txt"), "{name}");
}

#[test]
fn an_own_row_is_named_without_the_nonce_prefix() {
    // `messages.get` of an own message may answer with the row id `n:<nonce>`.
    let mut fake = Fake::new("export-messages")
        .answer("rooms.selected", |_| open_room())
        .answer("messages.get", |_| ok(real::timeline_message(&real::room(real::GUILD, real::CHANNEL), "n:1400000000000000777", real::ME, "Me", &[Text("mine")])))
        .start();
    fake.menu("export", "n:1400000000000000777");
    let name = fake.last("files.save")["name"].as_str().unwrap().to_owned();
    assert!(!name.contains(':'), "the host refuses a file name with a colon: {name}");
}

#[test]
fn the_format_setting_changes_the_extension() {
    for (format, ext) in [("text", "txt"), ("markdown", "md"), ("json", "json")] {
        let mut fake = Fake::new("export-messages").setting("format", json!(format)).answer("messages.history", |_| page()).start();
        fake.command_in("export-messages", json!({}), &room());
        assert_eq!(fake.last("files.save")["name"], format!("messages.{ext}"));
    }
    let mut fake = Fake::new("export-messages").setting("attachments", json!(false)).answer("messages.history", |_| page()).start();
    fake.command_in("export-messages", json!({ "count": 1000 }), &room());
    assert_eq!(fake.last("messages.history"), json!({ "room": room(), "limit": 500 }));
}
