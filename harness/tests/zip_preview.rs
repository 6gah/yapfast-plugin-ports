//! Zip Preview in the helper: the menu row reads the message's ZIP attachment
//! (from the picture store, or fetched from Discord) and lists what is inside.
use ports_harness::{Fake, base64, ok, words};
use serde_json::json;

/// A stored-only ZIP of `files`, as bytes.
fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut directory = Vec::new();
    for (name, data) in files {
        let offset = out.len() as u32;
        out.extend([0x50, 0x4b, 0x03, 0x04, 20, 0, 0, 0, 0, 0, 0, 0, 0x21, 0x00]);
        out.extend(0u32.to_le_bytes());
        out.extend((data.len() as u32).to_le_bytes());
        out.extend((data.len() as u32).to_le_bytes());
        out.extend((name.len() as u16).to_le_bytes());
        out.extend(0u16.to_le_bytes());
        out.extend(name.as_bytes());
        out.extend(*data);
        directory.extend([0x50, 0x4b, 0x01, 0x02, 20, 0, 20, 0, 0, 0, 0, 0, 0x00, 0x60, 0x21, 0x58]);
        directory.extend(0u32.to_le_bytes());
        directory.extend((data.len() as u32).to_le_bytes());
        directory.extend((data.len() as u32).to_le_bytes());
        directory.extend((name.len() as u16).to_le_bytes());
        directory.extend([0u8; 12]);
        directory.extend(offset.to_le_bytes());
        directory.extend(name.as_bytes());
    }
    let start = out.len() as u32;
    out.extend(&directory);
    out.extend([0x50, 0x4b, 0x05, 0x06, 0, 0, 0, 0]);
    out.extend((files.len() as u16).to_le_bytes());
    out.extend((files.len() as u16).to_le_bytes());
    out.extend((directory.len() as u32).to_le_bytes());
    out.extend(start.to_le_bytes());
    out.extend([0, 0]);
    out
}

#[test]
fn the_contents_are_listed() {
    let bytes = zip(&[("readme.txt", b"hello"), ("src/main.rs", b"fn main() {}")]);
    let encoded = base64(&bytes);
    let mut fake = Fake::new("zip-preview")
        .answer("messages.get", |_| ok(json!({ "id": "d:9", "room": "discord:1:2", "body": "", "at": 1, "author": { "id": "5", "name": "bo" },
            "attachments": [{ "id": "1", "name": "pack.zip", "bytes": 200, "media": "discord://attachment/1" }, { "id": "2", "name": "cat.png", "bytes": 5, "media": "discord://attachment/2" }] })))
        .answer("media.get", move |_| ok(json!({ "bytes": 100, "bytes_base64": encoded })))
        .start();
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({}));
    fake.menu("zip", "d:9");
    assert_eq!(fake.last("media.get"), json!({ "url": "discord://attachment/1" }));
    // Equicord's browser: the root's folders as links, its files with their size.
    let shown = words(&fake.slots["dialog"]);
    assert!(shown.contains("readme.txt") && shown.contains("(5 B)") && shown.contains("src/") && !shown.contains("main.rs"), "{shown}");
    fake.click("dialog", "dir.0", "");
    let inside = words(&fake.slots["dialog"]);
    assert!(inside.contains("main.rs") && inside.contains("(12 B)") && !inside.contains("readme.txt"), "{inside}");
    fake.click("dialog", "crumb.0", "");
    assert!(words(&fake.slots["dialog"]).contains("readme.txt"));
    // A file opens as text in Equicord's file view, with Copy and Back.
    fake.click("dialog", "file.0", "");
    let file = words(&fake.slots["dialog"]);
    assert!(file.contains("readme.txt") && file.contains("hello") && file.contains("Copy"), "{file}");
    fake.click("dialog", "copy.0", "");
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "hello" }));
    fake.click("dialog", "back", "");
    assert!(words(&fake.slots["dialog"]).contains("(5 B)"));
    fake.keep_drawings("zip-preview");
    fake.assert_clean();
}

#[test]
fn something_that_is_not_a_zip_is_said() {
    let encoded = base64(b"this is not a zip file at all, no");
    let mut fake = Fake::new("zip-preview")
        .answer("messages.get", |_| ok(json!({ "id": "d:9", "room": "discord:1:2", "body": "", "at": 1, "author": { "id": "5", "name": "bo" },
            "attachments": [{ "id": "1", "name": "pack.zip", "bytes": 200, "media": "discord://attachment/1" }] })))
        .answer("media.get", move |_| ok(json!({ "bytes": 33, "bytes_base64": encoded })))
        .start();
    fake.menu("zip", "d:9");
    assert!(words(&fake.slots["dialog"]).contains("isn't a ZIP"));
    fake.assert_clean();
}

/// An attachment Yapfast hasn't drawn is fetched from Discord's CDN and
/// answered later; the list opens when it comes.
#[test]
fn a_file_fetched_later_is_listed_when_it_comes() {
    let bytes = zip(&[("notes.md", b"# hi")]);
    let mut fake = Fake::new("zip-preview")
        .answer("messages.get", |_| ok(json!({ "id": "d:9", "room": "discord:1:2", "body": "", "at": 1, "author": { "id": "5", "name": "bo" },
            "attachments": [{ "id": "1", "name": "pack.zip", "bytes": 200, "media": "https://cdn.discordapp.com/attachments/2/1/pack.zip" }] })))
        .answer("media.get", |_| ports_harness::pending("media"))
        .start();
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({}));
    fake.menu("zip", "d:9");
    assert!(!fake.slots.contains_key("dialog") || !words(&fake.slots["dialog"]).contains("notes.md"));
    fake.finish("media.get", ok(json!({ "bytes": bytes.len(), "bytes_base64": base64(&bytes) })));
    assert!(words(&fake.slots["dialog"]).contains("notes.md"));
    fake.assert_clean();
}
