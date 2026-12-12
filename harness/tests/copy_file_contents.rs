//! Copy File Contents in the helper: the message's row reads its text file
//! (held, or fetched later from Discord's CDN) and copies it.
use ports_harness::{Fake, base64, denied, ok, pending, words};
use serde_json::json;

const ROOM: &str = "discord:111111111111111111:222222222222222222";

fn message(files: serde_json::Value) -> serde_json::Value {
    ok(json!({ "id": "d:9", "room": ROOM, "body": "", "at": 1, "author": { "id": "5", "name": "bo" }, "attachments": files }))
}

#[test]
fn a_text_file_is_copied() {
    let text = "fn main() {\r\n    println!(\"hi\");\r\n}\r\n";
    let encoded = base64(text.as_bytes());
    let mut fake = Fake::new("copy-file-contents")
        .answer("messages.get", |_| {
            message(json!([
                { "id": "d:9:0", "name": "cat.png", "bytes": 5, "media": "https://cdn.discordapp.com/attachments/2/1/cat.png", "content_type": "image/png" },
                { "id": "d:9:1", "name": "main.rs", "bytes": 40, "media": "https://cdn.discordapp.com/attachments/2/2/main.rs" }
            ]))
        })
        .answer("media.get", move |_| ok(json!({ "bytes": 40, "bytes_base64": encoded })))
        .start();
    fake.event("room_selected", Some(ROOM), None, true, json!({ "id": ROOM, "name": "general", "network": "discord" }));
    fake.menu("copy", "d:9");
    assert_eq!(fake.last("messages.get"), json!({ "room": ROOM, "message": "d:9" }));
    assert_eq!(fake.last("media.get"), json!({ "url": "https://cdn.discordapp.com/attachments/2/2/main.rs" }));
    assert_eq!(fake.last("clipboard.write"), json!({ "text": text }));
    assert!(fake.toasts.iter().any(|t| t == "Copied to clipboard!"), "{:?}", fake.toasts);

    // Shown first, with plain line endings, then copied from the window.
    fake.change(json!({ "preview": true, "unix_lines": true }));
    fake.menu("copy", "d:9");
    let shown = words(&fake.slots["dialog"]);
    assert!(shown.contains("println!") && shown.contains("main.rs") && shown.contains("Copy File Contents"), "{shown}");
    fake.keep_drawings("copy-file-contents");
    fake.click("dialog", "copy.ready", ROOM);
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "fn main() {\n    println!(\"hi\");\n}\n" }));
    fake.assert_clean();
}

#[test]
fn several_files_ask_and_a_late_one_still_copies() {
    let mut fake = Fake::new("copy-file-contents")
        .answer("messages.get", |_| {
            message(json!([
                { "id": "d:9:0", "name": "a.log", "bytes": 10, "media": "https://cdn.discordapp.com/attachments/2/1/a.log" },
                { "id": "d:9:1", "name": "b.json", "bytes": 10, "media": "https://cdn.discordapp.com/attachments/2/2/b.json" },
                { "id": "d:9:2", "name": "huge.txt", "bytes": 5_000_000, "media": "https://cdn.discordapp.com/attachments/2/3/huge.txt" },
                { "id": "d:9:3", "name": "blob.bin", "bytes": 3, "media": "https://cdn.discordapp.com/attachments/2/4/blob.bin" }
            ]))
        })
        .answer("media.get", |_| pending("media"))
        .start();
    fake.event("room_selected", Some(ROOM), None, true, json!({ "id": ROOM, "name": "general", "network": "discord" }));
    fake.menu("copy", "d:9");
    let shown = words(&fake.slots["dialog"]);
    assert!(shown.contains("a.log") && shown.contains("b.json") && shown.contains("huge.txt") && !shown.contains("blob.bin"), "{shown}");
    fake.click("dialog", "file.1", ROOM);
    fake.finish("media.get", ok(json!({ "bytes": 8, "bytes_base64": base64(b"{\"a\":1}") })));
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "{\"a\":1}" }));

    // Too big for one answer: said, nothing read.
    fake.clear();
    fake.click("dialog", "file.2", ROOM);
    assert!(fake.called_with("media.get").is_empty());
    assert!(words(&fake.slots["dialog"]).contains("can't be copied from here"));
    fake.assert_clean();
}

#[test]
fn a_refused_copy_offers_a_button() {
    let mut fake = Fake::new("copy-file-contents")
        .answer("messages.get", |_| message(json!([{ "id": "d:9:0", "name": "a.txt", "bytes": 2, "media": "https://cdn.discordapp.com/attachments/2/1/a.txt" }])))
        .answer("media.get", |_| ok(json!({ "bytes": 2, "bytes_base64": base64(b"hi") })))
        .answer("clipboard.write", |_| denied("`clipboard.write` needs a recent click"))
        .answer("rooms.selected", |_| ok(json!({ "id": ROOM, "name": "general", "network": "discord" })))
        .start();
    fake.menu("copy", "d:9");
    assert_eq!(fake.last("messages.get"), json!({ "room": ROOM, "message": "d:9" }), "the open room, asked for");
    assert!(words(&fake.slots["dialog"]).contains("Copy"));
    assert!(fake.slots["dialog"].to_string().contains("copy.ready"));
    fake.assert_clean();
}

#[test]
fn the_settings_page_has_groups() {
    let mut fake = ports_harness::Fake::new("copy-file-contents").start();
    fake.input(serde_json::json!({ "kind": "widget", "slot": "settings.page", "id": "#opened", "value": "", "subject": "" }));
    let page = fake.slots["settings.page"].to_string();
    for words in ["Which files", "Copying", "extensions", "settings_form"] {
        assert!(page.contains(words), "{words}: {page}");
    }
    fake.keep_drawings("copy-file-contents-page");
}
