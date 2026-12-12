//! Image Filename in the helper: pictures' names go under their message.
use ports_harness::{Fake, ok};
use serde_json::json;

fn message(id: &str, files: serde_json::Value) -> serde_json::Value {
    json!({ "id": id, "room": "discord:1:2", "body": "look", "at": 1,
            "author": { "id": "7", "name": "ada" }, "attachments": files })
}

fn file(name: &str, kind: &str) -> serde_json::Value {
    json!({ "id": name, "name": name, "bytes": 3000, "media": "discord://x", "content_type": kind })
}

#[test]
fn names_come_from_history_and_new_messages() {
    let mut fake = Fake::new("image-filename")
        .answer("messages.history", |_| ok(json!([message("d:1", json!([file("cat.png", "image/png"), file("a.txt", "text/plain")]))])))
        .start();
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({}));
    let line = fake.decorate("discord:1:2", "d:1", "7", "look", false);
    assert_eq!(line["annotation"]["text"], "cat.png");
    fake.event("message_create", Some("discord:1:2"), Some("7"), false, message("d:2", json!([file("b.gif", "image/gif")])));
    assert_eq!(fake.decorate("discord:1:2", "d:2", "7", "look", false)["annotation"]["text"], "b.gif");
    let none = fake.decorate("discord:1:2", "d:3", "7", "look", false);
    assert!(none.get("annotation").is_none() || none["annotation"].is_null());
    fake.assert_clean();
}

#[test]
fn settings_widen_and_size_it() {
    let mut fake = Fake::new("image-filename")
        .setting("all_files", json!(true))
        .setting("sizes", json!(true))
        .answer("messages.history", |_| ok(json!([])))
        .start();
    fake.event("message_create", Some("discord:1:2"), Some("7"), false, message("d:5", json!([file("a.txt", "text/plain")])));
    assert_eq!(fake.decorate("discord:1:2", "d:5", "7", "look", false)["annotation"]["text"], "a.txt (2 KB)");
}

#[test]
fn a_row_of_pictures_for_the_screenshot() {
    let files = json!([
        { "id": "f1", "name": "IMG_20261121_183455_holiday_in_the_mountains_with_everyone_final_v2.jpg", "bytes": 4_812_000, "media": "discord://f1", "content_type": "image/jpeg" },
        { "id": "f2", "name": "cat.gif", "bytes": 912_000, "media": "discord://f2", "content_type": "image/gif" },
        { "id": "f3", "name": "screenshot.png", "bytes": 230_000, "media": "discord://f3", "content_type": "image/png" }
    ]);
    let mut fake = Fake::new("image-filename")
        .setting("sizes", json!(true))
        .answer("messages.history", move |_| ok(json!([message("d:10", files.clone())])))
        .start();
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({}));
    let line = fake.decorate("discord:1:2", "d:10", "7", "look", false);
    let text = line["annotation"]["text"].as_str().unwrap();
    assert!(text.contains("cat.gif (890 KB)") && text.contains("(4.6 MB)"), "{text}");
    fake.keep_drawings("image-filename");
    fake.assert_clean();
}

#[test]
fn full_addresses_when_asked_and_for_gifs() {
    let files = json!([
        { "id": "f1", "name": "cat.png", "bytes": 10, "media": "https://cdn.discordapp.com/attachments/2/31/cat.png", "content_type": "image/png" },
        { "id": "f2", "name": "dance.gif", "bytes": 10, "media": "https://cdn.discordapp.com/attachments/2/32/dance.gif", "content_type": "image/gif" }
    ]);
    let mut fake = Fake::new("image-filename").answer("messages.history", |_| ok(json!([]))).start();
    fake.event("message_create", Some("discord:1:2"), Some("7"), false, message("d:20", files));
    let text = fake.decorate("discord:1:2", "d:20", "7", "look", false)["annotation"]["text"].clone();
    assert_eq!(text, "cat.png, https://cdn.discordapp.com/attachments/2/32/dance.gif", "a GIF by its address, as the original");
    fake.change(json!({ "show_full_url": true }));
    let text = fake.decorate("discord:1:2", "d:20", "7", "look", false)["annotation"]["text"].clone();
    assert_eq!(text, "https://cdn.discordapp.com/attachments/2/31/cat.png, https://cdn.discordapp.com/attachments/2/32/dance.gif");
    fake.assert_clean();
}
