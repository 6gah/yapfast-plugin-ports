//! Favorite Anything, function pass: the message menu's `d:<snowflake>` target reaches
//! `messages.get` on the open room, links are kept, and send/insert put clean text on the wire.
use ports_harness::{Fake, ok, real, real::Part::*};
use serde_json::{Value, json};

fn on_screen(parts: &[real::Part], files: Value) -> Value {
    let room = real::room(real::GUILD, real::CHANNEL);
    let mut view = real::timeline_message(&room, &real::message_id(real::MESSAGE), real::ALICE, "Alice", parts);
    view["attachments"] = files;
    view
}

fn fake_with(view: Value) -> Fake {
    Fake::new("favorite-anything")
        .answer("messages.get", move |_| ok(view.clone()))
        .start()
}

fn no_internal_ids(text: &str) {
    for bad in ["discord:", "d:14", "n:", "e:14"] {
        assert!(!text.contains(bad), "`{bad}` leaked into {text}");
    }
}

#[test]
fn the_menu_target_is_asked_by_the_open_room_and_item() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let view = on_screen(&[Text("lol <https://tenor.com/view/cat-dance-123> "), User { id: real::BOB, name: "Bob" }], json!([]));
    let mut fake = fake_with(view);
    fake.event("room_selected", Some(&room), None, false, real::room_view(&room, "general"));
    fake.menu("favourite", &real::menu_message(real::MESSAGE));
    assert_eq!(fake.last("messages.get"), json!({ "room": room, "message": real::message_id(real::MESSAGE) }));
    assert_eq!(fake.storage["all"], json!([{ "text": "https://tenor.com/view/cat-dance-123", "folder": "Favourites" }]));
    // Insert puts the link and a space in the composer of the room the tab is in.
    fake.click("picker.tab", "use.0", &room);
    assert_eq!(fake.last("composer.insert"), json!({ "room": room, "text": "https://tenor.com/view/cat-dance-123 " }));
    // "Sends it at once" sends exactly the link.
    fake.change(json!({ "click": "send" }));
    fake.click("picker.tab", "use.0", &room);
    assert_eq!(fake.last("messages.send"), json!({ "room": room, "body": "https://tenor.com/view/cat-dance-123" }));
    fake.change(json!({ "copy_button": true }));
    fake.click("picker.tab", "copy.0", &room);
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "https://tenor.com/view/cat-dance-123" }));
    for call in fake.calls.iter().filter(|c| c.method == "messages.send" || c.method == "composer.insert" || c.method == "clipboard.write") {
        no_internal_ids(&call.payload.to_string().replace(&real::room(real::GUILD, real::CHANNEL), "ROOM"));
    }
}

#[test]
fn works_when_started_after_the_room_was_opened() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let selected = room.clone();
    let view = on_screen(&[Text("https://tenor.com/view/x-1")], json!([]));
    let mut fake = Fake::new("favorite-anything")
        .answer("messages.get", move |_| ok(view.clone()))
        .answer("rooms.selected", move |_| ok(real::room_view(&selected, "general")))
        .start();
    fake.menu("favourite", &real::menu_message(real::MESSAGE));
    assert_eq!(fake.last("messages.get")["room"], json!(room), "no room_selected was ever sent");
    assert_eq!(fake.storage["all"].as_array().map(Vec::len), Some(1));
}

#[test]
fn settings_whole_text_files_duplicates_and_folder() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let file = json!([{ "id": format!("{}:0", real::message_id(real::MESSAGE)), "name": "cat.gif", "bytes": 3, "media": "https://cdn.discordapp.com/a/cat.gif" }]);
    let view = on_screen(&[Text("look https://example.test/a.gif here")], file);
    let mut fake = fake_with(view);
    fake.event("room_selected", Some(&room), None, false, real::room_view(&room, "general"));
    fake.change(json!({ "whole": "text", "files": false, "folder": "Memes" }));
    fake.menu("favourite", &real::menu_message(real::MESSAGE));
    assert_eq!(fake.storage["all"], json!([{ "text": "look https://example.test/a.gif here", "folder": "Memes" }]));
    fake.menu("favourite", &real::menu_message(real::MESSAGE));
    assert_eq!(fake.storage["all"].as_array().unwrap().len(), 1, "duplicates prevented");
    assert_eq!(fake.toasts.last().unwrap(), "Already in your favourites");
    fake.change(json!({ "prevent_duplicates": false, "whole": "links", "files": true }));
    fake.menu("favourite", &real::menu_message(real::MESSAGE));
    let all = fake.storage["all"].as_array().unwrap().clone();
    assert_eq!(all.len(), 3, "{all:?}");
    assert_eq!(all[1]["media"], "https://cdn.discordapp.com/a/cat.gif");
    assert_eq!(all[2]["text"], "https://example.test/a.gif");
}
