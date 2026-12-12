//! Image Filename, function pass: history (timeline shape) and live events (live shape) both
//! reach decorate, which asks by the `d:<snowflake>` item.
use ports_harness::{Fake, ok, real, real::Part::*};
use serde_json::{Value, json};

const CDN: &str = "https://cdn.discordapp.com/attachments/1/2/cat.png?ex=1&is=2&hm=3";

fn timeline(row: &str, files: Value) -> Value {
    let room = real::room(real::GUILD, real::CHANNEL);
    let mut view = real::timeline_message(&room, row, real::ALICE, "Alice", &[Text("look")]);
    view["attachments"] = files;
    view
}

fn live(snowflake: &str, files: Value) -> Value {
    let room = real::room(real::GUILD, real::CHANNEL);
    let mut view = real::message(&room, snowflake, real::ALICE, "Alice", &[Text("look")]);
    view["attachments"] = files;
    view
}

fn text(decoration: &Value) -> Option<&str> {
    decoration["annotation"]["text"].as_str()
}

#[test]
fn history_of_the_open_room_names_pictures_under_their_message() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let row = real::message_id(real::MESSAGE);
    let files = json!([
        { "id": format!("{row}:0"), "name": "cat.png", "bytes": 3000, "media": CDN, "content_type": "image/png" },
        { "id": format!("{row}:1"), "name": "notes.txt", "bytes": 5, "media": "https://cdn.discordapp.com/x/notes.txt", "content_type": "text/plain" },
    ]);
    let answer = timeline(&row, files);
    let mut fake = Fake::new("image-filename")
        .answer("messages.history", move |_| ok(json!([answer.clone()])))
        .start();
    fake.event("room_selected", Some(&room), None, false, real::room_view(&room, "general"));
    assert_eq!(fake.last("messages.history")["room"], json!(room));
    let d = fake.decorate(&room, &row, "Alice", "look", false);
    assert_eq!(text(&d), Some("cat.png"), "{d}");
    // Show-full-url / sizes / all files switch the line.
    fake.change(json!({ "all_files": true, "sizes": true }));
    assert_eq!(text(&fake.decorate(&room, &row, "Alice", "look", false)), Some("cat.png (2 KB), notes.txt (5 B)"));
    fake.change(json!({ "show_full_url": true, "sizes": false, "all_files": false }));
    assert_eq!(text(&fake.decorate(&room, &row, "Alice", "look", false)), Some(CDN), "the full address on the wire is what the host gave");
    fake.assert_clean();
}

#[test]
fn live_messages_with_live_attachment_ids_decorate_by_item() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let mut fake = Fake::new("image-filename").answer("messages.history", |_| ok(json!([]))).start();
    let files = json!([real::live_attachment(real::MESSAGE, 0, "dog.gif", "https://cdn.discordapp.com/a/dog.gif")]);
    let mut view = live(real::MESSAGE, files);
    view["attachments"][0]["content_type"] = json!("image/gif");
    fake.event("message_create", Some(&room), Some(real::ALICE), false, view);
    let item = real::message_id(real::MESSAGE);
    assert_eq!(text(&fake.decorate(&room, &item, "Alice", "look", false)), Some("https://cdn.discordapp.com/a/dog.gif"), "a GIF shows its address");
    // An edit that removes the files clears the line.
    fake.event("message_update", Some(&room), Some(real::ALICE), false, live(real::MESSAGE, json!([])));
    assert!(fake.decorate(&room, &item, "Alice", "look", false).is_null());
}

#[test]
fn min_setting_and_other_messages() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let mut fake = Fake::new("image-filename").setting("min", json!(2)).answer("messages.history", |_| ok(json!([]))).start();
    let one = json!([{ "id": "1400000000000000001:0", "name": "a.png", "bytes": 1, "media": CDN, "content_type": "image/png" }]);
    fake.event("message_create", Some(&room), Some(real::ALICE), false, live(real::MESSAGE, one));
    assert!(fake.decorate(&room, &real::message_id(real::MESSAGE), "Alice", "x", false).is_null(), "one picture is under min 2");
    assert!(fake.decorate(&room, &real::message_id("1400000000000000777"), "Alice", "x", false).is_null());
}
