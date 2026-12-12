//! Guild Picker Dumper, function pass: the server menu's target is `discord:<guild>`, the lists use
//! bare guilds; files are fetched from Discord's CDN by emoji/sticker id and saved with clean names.
use ports_harness::{Fake, base64, ok, real, words};
use serde_json::json;

fn fake(settings: &[(&str, serde_json::Value)]) -> Fake {
    let mut builder = Fake::new("guild-picker-dumper")
        .setting("packing", json!("files"))
        .answer("servers.list", |_| ok(json!([{ "id": real::GUILD, "name": "Cats: the \"best\"/server", "muted": false, "muted_channels": [] }])))
        .answer("servers.details", |payload| {
            assert_eq!(payload["server"], real::GUILD, "servers.details gets the bare guild: {payload}");
            ok(json!({ "roles": [], "permissions": "0", "emojis": [
                { "id": real::EMOJI, "name": "kekw", "animated": false, "url": "u", "available": true },
                { "id": "1500000000000000009", "name": "gone", "animated": true, "url": "u", "available": false } ],
              "stickers": [{ "id": real::STICKER, "name": "wave", "format": 1, "url": "u" }] }))
        })
        .answer("media.get", |_| {
            let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
            bytes.resize(100, 1);
            ok(json!({ "bytes": bytes.len(), "bytes_base64": base64(&bytes) }))
        });
    for (key, value) in settings {
        builder = builder.setting(key, value.clone());
    }
    builder.start()
}

#[test]
fn the_prefixed_server_menu_target_is_stripped_and_files_come_from_the_cdn() {
    let mut fake = fake(&[("unavailable", json!(false))]);
    fake.menu("both", &real::menu_server(real::GUILD));
    assert_eq!(fake.last("servers.details"), json!({ "server": real::GUILD }));
    let urls: Vec<String> = fake.called_with("media.get").iter().map(|p| p["url"].as_str().unwrap().to_owned()).collect();
    assert_eq!(urls, [
        format!("https://cdn.discordapp.com/emojis/{}.png?size=512&quality=lossless", real::EMOJI),
        format!("https://media.discordapp.net/stickers/{}.png", real::STICKER),
    ], "the unavailable emoji is left out");
    let dialog = words(&fake.slots["dialog"]);
    assert!(dialog.contains("Download Cats: the \"best\"/server's emojis and stickers"), "the real server name, not an id: {dialog}");
    assert!(dialog.contains(&format!("Save kekw_{}.png", real::EMOJI)), "{dialog}");
    fake.click("dialog", "save", "");
    let saved = fake.last("files.save");
    assert_eq!(saved["name"], format!("kekw_{}.png", real::EMOJI));
    assert!(!saved["name"].as_str().unwrap().contains("discord:"));
}

#[test]
fn zip_names_are_safe_and_the_server_header_target_is_the_same() {
    let mut fake = fake(&[("packing", json!("zip"))]);
    fake.menu("emojis", &real::menu_server(real::GUILD));
    fake.click("dialog", "save", "");
    let name = fake.last("files.save")["name"].as_str().unwrap().to_owned();
    assert_eq!(name, "Cats_ the _best__server-emojis.zip", "no path or quote characters in a file name");
}

#[test]
fn settings_choose_naming_size_and_extension() {
    let mut fake = fake(&[("naming", json!("id")), ("emoji_size", json!("original")), ("unavailable", json!(false))]);
    fake.menu("emojis", &real::menu_server(real::GUILD));
    assert_eq!(fake.called_with("media.get")[0]["url"], format!("https://cdn.discordapp.com/emojis/{}.png", real::EMOJI));
    fake.click("dialog", "save", "");
    assert_eq!(fake.last("files.save")["name"], format!("{}.png", real::EMOJI));
}

#[test]
fn a_bare_target_and_an_unlisted_server_still_work() {
    let mut fake = Fake::new("guild-picker-dumper")
        .setting("packing", json!("files"))
        .answer("servers.list", |_| ok(json!([])))
        .answer("servers.details", |_| ok(json!({ "roles": [], "permissions": "0", "emojis": [], "stickers": [] })))
        .start();
    fake.menu("both", real::GUILD);
    assert_eq!(fake.last("servers.details"), json!({ "server": real::GUILD }));
    assert!(words(&fake.slots["dialog"]).contains("no emoji or stickers"));
}
