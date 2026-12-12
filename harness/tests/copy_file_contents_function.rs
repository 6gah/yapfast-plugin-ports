//! Copy File Contents with the real host's shapes: the menu hands `d:<snowflake>`,
//! the open room comes from `rooms.selected`, attachments are timeline-shaped.
use ports_harness::{Fake, base64, denied, ok, real};
use serde_json::{Value, json};

fn room() -> String {
    real::room(real::GUILD, real::CHANNEL)
}

fn with_files(files: Value) -> Value {
    let mut view = real::timeline_message(&room(), &real::message_id(real::MESSAGE), real::ALICE, "Alice", &[]);
    view["attachments"] = files;
    view
}

fn file(index: usize, name: &str, bytes: u64) -> Value {
    json!({ "id": real::menu_image(&real::message_id(real::MESSAGE), index), "name": name, "bytes": bytes,
            "media": format!("https://cdn.discordapp.com/attachments/{}/{}/{name}", real::CHANNEL, real::MESSAGE) })
}

#[test]
fn the_message_item_and_the_open_room_reach_messages_get_and_the_text_reaches_the_clipboard() {
    let text = "line one\r\nline two\r\n";
    let encoded = base64(text.as_bytes());
    let mut fake = Fake::new("copy-file-contents")
        .answer("rooms.selected", |_| ok(real::room_view(&real::room(real::GUILD, real::CHANNEL), "general")))
        .answer("messages.get", |_| ok(with_files(json!([file(0, "pic.png", 5), file(1, "notes.txt", 20)]))))
        .answer("media.get", move |_| ok(json!({ "bytes": 20, "bytes_base64": encoded })))
        .start();
    // No room_selected event was ever seen (the plugin started with the room open).
    fake.menu("copy", &real::menu_message(real::MESSAGE));
    assert_eq!(fake.last("messages.get"), json!({ "room": room(), "message": "d:1400000000000000001" }));
    assert_eq!(fake.last("media.get")["url"], format!("https://cdn.discordapp.com/attachments/{}/{}/notes.txt", real::CHANNEL, real::MESSAGE));
    assert_eq!(fake.last("clipboard.write"), json!({ "text": text }));
    // unix_lines setting.
    fake.change(json!({ "unix_lines": true }));
    fake.menu("copy", &real::menu_message(real::MESSAGE));
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "line one\nline two\n" }));
    // toast off: no toast.
    fake.toasts.clear();
    fake.change(json!({ "toast": false }));
    fake.menu("copy", &real::menu_message(real::MESSAGE));
    assert!(fake.toasts.is_empty(), "{:?}", fake.toasts);
    fake.assert_clean();
}

#[test]
fn settings_choose_which_files_count() {
    let mut fake = Fake::new("copy-file-contents")
        .answer("rooms.selected", |_| ok(real::room_view(&real::room(real::GUILD, real::CHANNEL), "general")))
        .answer("messages.get", |_| ok(with_files(json!([file(0, "level.xyz", 3)]))))
        .answer("media.get", |_| ok(json!({ "bytes": 3, "bytes_base64": base64(b"abc") })))
        .start();
    fake.menu("copy", "d:1400000000000000001");
    assert!(fake.called_with("clipboard.write").is_empty(), "an unknown extension isn't a text file");
    fake.change(json!({ "extensions": ".xyz, pdq" }));
    fake.menu("copy", "d:1400000000000000001");
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "abc" }));
}

/// An own message sent this session is `n:<nonce>` on the timeline but the menu hands its
/// item `d:<snowflake>`, which `messages.get` on the open room doesn't find (seed #7):
/// the port must say so rather than copy nothing in silence.
#[test]
fn a_message_the_host_cannot_find_is_said() {
    let mut fake = Fake::new("copy-file-contents")
        .answer("rooms.selected", |_| ok(real::room_view(&real::room(real::GUILD, real::CHANNEL), "general")))
        .answer("messages.get", |_| denied("no such message"))
        .start();
    fake.menu("copy", "d:1400000000000000001");
    assert!(fake.toasts.iter().any(|t| t.starts_with("Couldn't read that message")), "{:?}", fake.toasts);
}
