//! Guild Picker Dumper in the helper: a server's menu reads its emoji and
//! stickers and hands them to the save dialog as zip parts, a click each, or
//! one file each.
use ports_harness::{Fake, base64, ok, words};
use serde_json::json;

const SERVER: &str = "500000000000000005";

fn png(size: usize) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
    bytes.resize(size, 7);
    bytes
}

fn decode(text: &str) -> Vec<u8> {
    // The harness writes base64; reading it back is the standard alphabet.
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = Vec::new();
    let mut buffer = 0u32;
    let mut bits = 0;
    for byte in text.bytes().filter(|b| *b != b'=') {
        buffer = (buffer << 6) | alphabet.iter().position(|a| *a == byte).unwrap() as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    out
}

fn fake(packing: &str) -> Fake {
    Fake::new("guild-picker-dumper")
        .setting("packing", json!(packing))
        .setting("part_kb", json!(64))
        .setting("list", json!(true))
        .answer("servers.list", |_| ok(json!([{ "id": SERVER, "name": "Cats", "muted": false, "muted_channels": [] }])))
        .answer("servers.details", |_| ok(json!({ "roles": [], "emojis": [
            { "id": "1", "name": "kekw", "animated": false, "url": "", "available": true },
            { "id": "2", "name": "pog", "animated": false, "url": "", "available": true },
            { "id": "3", "name": "blob", "animated": true, "url": "", "available": true } ],
          "stickers": [{ "id": "10", "name": "wave", "format": 2, "url": "" }] })))
        .answer("media.get", |payload| {
            let url = payload["url"].as_str().unwrap_or_default();
            let bytes = if url.contains(".gif") { b"GIF89a....".to_vec() } else { png(40 << 10) };
            ok(json!({ "bytes": bytes.len(), "bytes_base64": base64(&bytes) }))
        })
        .start()
}

#[test]
fn a_server_is_saved_in_zip_parts_a_click_each() {
    let mut fake = fake("zip");
    fake.menu("both", SERVER);
    assert_eq!(fake.last("servers.details"), json!({ "server": SERVER }));
    let reads: Vec<String> = fake.called_with("media.get").iter().map(|p| p["url"].as_str().unwrap().to_owned()).collect();
    assert_eq!(reads[0], "https://cdn.discordapp.com/emojis/1.png?size=512&quality=lossless");
    let dialog = words(&fake.slots["dialog"]);
    assert!(dialog.contains("Download Cats's emojis and stickers") && dialog.contains("Save Cats-emojis-and-stickers.zip"), "{dialog}");
    fake.input(json!({ "kind": "widget", "slot": "settings.page", "id": "#opened", "value": "", "subject": "" }));
    let captions = sections_cover_every_setting(&fake.slots["settings.page"], "guild-picker-dumper");
    assert_eq!(captions, ["Files", "Zip files", "Emoji", "Stickers"]);
    fake.keep_drawings("guild-picker-dumper");

    // Each click saves one part; the parts are zips with the files in folders.
    let mut names = Vec::new();
    let mut files = String::new();
    for _ in 0..10 {
        if !words(&fake.slots["dialog"]).contains("Save ") {
            break;
        }
        fake.click("dialog", "save", "");
        let saved = fake.finish("files.save", ok(json!({ "saved": true, "name": "x.zip" })));
        let bytes = decode(saved["bytes_base64"].as_str().unwrap());
        assert!(bytes.starts_with(b"PK\x03\x04") && bytes.len() <= 64 << 10, "{}", bytes.len());
        files.push_str(&String::from_utf8_lossy(&bytes));
        names.push(saved["name"].as_str().unwrap().to_owned());
    }
    assert_eq!(names[0], "Cats-emojis-and-stickers.zip");
    assert_eq!(names[1], "Cats-emojis-and-stickers-2.zip");
    assert_eq!(names.len(), 3, "{names:?}");
    for file in ["emojis/kekw_1.png", "emojis/pog_2.png", "emojis/blob_3.gif", "stickers/wave_10.apng", "Cats-emojis-and-stickers-list.json"] {
        assert!(files.contains(file), "{file} missing");
    }
    assert!(words(&fake.slots["dialog"]).contains("Done:"), "{}", words(&fake.slots["dialog"]));
    fake.assert_clean();
}

#[test]
fn one_file_each() {
    let mut fake = fake("files");
    fake.change(json!({ "naming": "name" }));
    fake.menu("stickers", SERVER);
    fake.click("dialog", "save", "");
    let saved = fake.finish("files.save", ok(json!({ "saved": true, "name": "wave.apng" })));
    assert_eq!(saved["name"], "wave.apng");
    fake.click("dialog", "save", "");
    assert_eq!(fake.finish("files.save", ok(json!({ "saved": true })))["name"], "Cats-stickers-list.json");
    assert!(words(&fake.slots["dialog"]).contains("Done: 2 files saved."));
    fake.assert_clean();
}

/// Every manifest setting is drawn once, in a section's form under a caption,
/// and the page has no catch-all form.
fn sections_cover_every_setting(page: &serde_json::Value, port: &str) -> Vec<String> {
    let manifest: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(ports_harness::folder(port).join("yapfast-plugin.json")).unwrap()).unwrap();
    let mut keys: Vec<String> = manifest["settings"].as_array().unwrap().iter().map(|s| s["key"].as_str().unwrap().to_owned()).collect();
    let mut drawn = Vec::new();
    let mut captions = Vec::new();
    for row in page["rows"].as_array().unwrap() {
        for cell in row["cells"].as_array().unwrap() {
            match cell["kind"].as_str() {
                Some("caption") => captions.push(cell["text"].as_str().unwrap().to_owned()),
                Some("settings_form") => {
                    let options = cell["options"].as_array().unwrap();
                    assert!(!options.is_empty(), "a form of every setting: {cell}");
                    drawn.extend(options.iter().map(|key| key.as_str().unwrap().to_owned()));
                }
                _ => {}
            }
        }
    }
    let mut sorted = drawn.clone();
    sorted.sort();
    keys.sort();
    assert_eq!(sorted, keys, "each setting drawn once");
    captions
}
