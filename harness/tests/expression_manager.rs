//! Expression Manager in the helper: a reaction's, a sticker's and a
//! picture's menus open the clone dialog, which reads the file, adds it to a
//! server, saves it and copies its link.
use ports_harness::{Fake, base64, ok, words};
use serde_json::json;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";
const GIF: &[u8] = b"GIF89a\x01\0\x01\0";
const SERVER: &str = "500000000000000005";
const OTHER: &str = "600000000000000006";

fn fake() -> Fake {
    Fake::new("expression-manager")
        .answer("media.get", |payload| {
            let url = payload["url"].as_str().unwrap_or_default();
            let bytes: &[u8] = if url.contains("/stickers/777") {
                b"{\"v\":\"5.7\"}"
            } else if url.ends_with(".gif") {
                GIF
            } else {
                PNG
            };
            ok(json!({ "bytes": bytes.len(), "bytes_base64": base64(bytes) }))
        })
        .answer("messages.get", |_| ok(json!({ "id": "d:55", "room": "discord:500000000000000005:6", "body": "", "at": 1,
            "author": { "id": "7", "name": "bob" },
            "attachments": [{ "id": "1", "name": "dancing cat.gif", "bytes": 10, "media": "https://cdn.discordapp.com/attachments/6/55/dancing_cat.gif" }] })))
        .answer("servers.list", |_| ok(json!([
            { "id": SERVER, "name": "Cats", "muted": false, "muted_channels": [], "permissions": "8796093022208",
              "icon": "https://cdn.discordapp.com/icons/500000000000000005/abc.png" },
            { "id": OTHER, "name": "Dogs", "muted": false, "muted_channels": [], "permissions": "1024" } ])))
        .answer("servers.details", |payload| {
            let emojis = if payload["server"] == SERVER {
                json!([{ "id": "123456", "name": "kekw", "animated": false, "url": "", "available": true }])
            } else {
                json!([{ "id": "9", "name": "party", "animated": true, "url": "", "available": true }])
            };
            ok(json!({ "roles": [], "emojis": emojis, "stickers": [] }))
        })
        // Woken by the menu, it asks which conversation is open.
        .answer("rooms.selected", |_| ok(json!({ "id": "discord:500000000000000005:6", "name": "general", "network": "discord", "server": SERVER })))
        .start()
}

#[test]
fn an_emoji_is_cloned_saved_and_its_link_copied() {
    let mut fake = fake();
    // The emoji menu names a custom emoji `name:id`, and its input carries the emoji.
    let input = |name: &str, id: &str, animated: bool| Some(json!({ "key": format!("{name}:{id}"), "id": id, "name": name, "animated": animated }));
    fake.menu_with("emoji", "kekw:123456", None, input("kekw", "123456", false));
    assert!(fake.called_with("servers.details").is_empty(), "no list is read for an emoji whose id came with the menu");
    assert_eq!(fake.last("media.get")["url"], "https://cdn.discordapp.com/emojis/123456.png");
    let dialog = words(&fake.slots["dialog"]);
    assert!(dialog.contains("Clone :kekw:") && dialog.contains("PNG, 1 KB"), "{dialog}");
    // Cats has an icon, so it's a round tile; Dogs isn't offered: no permission to add there.
    let tree = fake.slots["dialog"].to_string();
    assert!(tree.contains(r#""kind":"tile""#) && tree.contains("https://cdn.discordapp.com/icons/500000000000000005/abc.png?size=64"), "{tree}");
    assert!(!tree.contains("Dogs"), "{tree}");
    fake.click("dialog", "srv.0", "");
    let added = fake.last("discord.add_emoji");
    assert_eq!(added["server"], SERVER);
    assert_eq!(added["name"], "kekw");
    assert_eq!(added["image_base64"], base64(PNG));
    assert!(fake.toasts.iter().any(|t| t == "Successfully cloned kekw to Cats!"), "{:?}", fake.toasts);
    fake.keep_drawings("expression-manager");

    fake.set_widget("dialog", "name", "kekw2", "");
    fake.click("dialog", "save", "");
    let saved = fake.waiting("files.save");
    assert_eq!(saved[0]["name"], "kekw2.png");
    fake.finish("files.save", ok(json!({ "saved": true, "name": "kekw2.png" })));
    fake.click("dialog", "copy", "");
    assert_eq!(fake.last("clipboard.write")["text"], "https://cdn.discordapp.com/emojis/123456.png?size=128&quality=lossless");

    // An animated one, as the input says.
    fake.menu_with("emoji-copy", "party:9", None, input("party", "9", true));
    assert_eq!(fake.last("clipboard.write")["text"], "https://cdn.discordapp.com/emojis/9.gif?size=128&quality=lossless");
    fake.menu("emoji", "👍");
    assert!(fake.toasts.iter().any(|t| t.starts_with("That's a Unicode emoji")));
    // A picture's menu, with the conversation asked for.
    fake.menu("image-emoji", "d:55:0");
    assert_eq!(fake.last("messages.get"), json!({ "message": "d:55", "room": "discord:500000000000000005:6" }));
    fake.assert_clean();
}

#[test]
fn stickers_and_pictures() {
    let mut fake = fake();
    fake.event("room_selected", Some("discord:500000000000000005:6"), None, true, json!({}));
    fake.event("message_create", Some("discord:500000000000000005:6"), Some("7"), false, json!({
        "id": "d:1", "room": "discord:500000000000000005:6", "body": "", "at": 1, "author": { "id": "7", "name": "bob" },
        "stickers": [{ "id": "777", "name": "wave" }] }));
    // A Lottie sticker can't be uploaded, and the dialog says why.
    fake.menu("sticker", "777");
    let dialog = words(&fake.slots["dialog"]);
    assert!(dialog.contains("Clone the sticker wave") && dialog.contains("Lottie"), "{dialog}");
    fake.menu("sticker-open", "777");
    assert_eq!(fake.last("open.url")["url"], "https://media.discordapp.net/stickers/777.png?size=512&lossless=true");

    // A picture in a message becomes a sticker.
    fake.menu("image-sticker", "d:55:0");
    assert_eq!(fake.last("messages.get"), json!({ "message": "d:55", "room": "discord:500000000000000005:6" }));
    assert_eq!(fake.last("media.get")["url"], "https://cdn.discordapp.com/attachments/6/55/dancing_cat.gif");
    fake.click("dialog", "srv.0", "");
    let added = fake.last("discord.add_sticker");
    assert_eq!(added["name"], "dancing cat");
    assert_eq!(added["tags"], "👻");
    assert_eq!(added["image_base64"], base64(GIF));
    fake.assert_clean();
}
