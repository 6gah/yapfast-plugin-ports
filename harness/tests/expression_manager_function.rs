//! Expression Manager with the real shapes: the emoji menu gives `name:id` (and the emoji in its
//! input), the picture menu gives `d:<id>:<index>`, servers are BARE everywhere (also for
//! `discord.add_emoji`), and the open room arrives as a start-up `room_selected`.
use ports_harness::{Fake, base64, ok, real};
use serde_json::json;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";

fn fake() -> Fake {
    Fake::new("expression-manager")
        .answer("media.get", |_| ok(json!({ "bytes": PNG.len(), "bytes_base64": base64(PNG) })))
        .answer("rooms.selected", |_| ok(real::room_view(&real::room(real::GUILD, real::CHANNEL), "general")))
        .answer("servers.list", |_| ok(json!([
            { "id": real::GUILD, "name": "Cats", "muted": false, "muted_channels": [], "permissions": "8" },
            { "id": "1300000000000000099", "name": "Dogs", "muted": false, "muted_channels": [], "permissions": "8" } ])))
        .answer("servers.details", |p| {
            let emojis = if p["server"] == real::GUILD { json!([{ "id": real::EMOJI, "name": "wave", "animated": false, "url": "", "available": true }]) } else { json!([]) };
            ok(json!({ "roles": [], "emojis": emojis, "stickers": [] }))
        })
        .answer("messages.get", |p| {
            let mut view = real::timeline_message(&real::room(real::GUILD, real::CHANNEL), p["message"].as_str().unwrap(), real::ME, "Me", &[]);
            view["attachments"] = json!([{ "id": format!("{}:0", p["message"].as_str().unwrap()), "name": "my cat.png", "bytes": 10, "media": "https://cdn.discordapp.com/attachments/1/2/my_cat.png" }]);
            ok(view)
        })
        .start()
}

#[test]
fn an_emoji_names_its_id_and_the_clone_goes_to_a_bare_server() {
    let mut fake = fake();
    fake.menu_with("emoji", &real::menu_emoji("wave", Some(real::EMOJI)), None, Some(real::menu_emoji_input("wave", real::EMOJI, false)));
    assert!(fake.called_with("servers.details").is_empty(), "the emoji's id came with the menu: no list is read for it");
    assert_eq!(fake.last("media.get")["url"], format!("https://cdn.discordapp.com/emojis/{}.png", real::EMOJI));
    fake.click("dialog", "srv.0", "");
    let added = fake.last("discord.add_emoji");
    assert!(added["server"] == real::GUILD || added["server"] == "1300000000000000099", "{added}");
    assert_eq!(added["name"], "wave");
    fake.assert_clean();
}

#[test]
fn copy_link_text_has_the_emoji_id_and_no_internal_prefix() {
    let mut fake = fake();
    fake.menu_with("emoji-copy", &real::menu_emoji("wave", Some(real::EMOJI)), None, Some(real::menu_emoji_input("wave", real::EMOJI, false)));
    let text = fake.last("clipboard.write")["text"].as_str().unwrap().to_owned();
    assert_eq!(text, format!("https://cdn.discordapp.com/emojis/{}.png?size=128&quality=lossless", real::EMOJI));
    // An animated emoji, as the menu input says.
    fake.menu_with("emoji-copy", &real::menu_emoji("wave", Some(real::EMOJI)), None, Some(real::menu_emoji_input("wave", real::EMOJI, true)));
    assert!(fake.last("clipboard.write")["text"].as_str().unwrap().contains(&format!("{}.gif", real::EMOJI)));
    fake.menu("sticker-copy", real::STICKER);
    assert_eq!(fake.last("clipboard.write")["text"], format!("https://media.discordapp.net/stickers/{}.png?size=512&lossless=true", real::STICKER));
}

#[test]
fn a_picture_on_your_own_sent_row_is_looked_up_by_its_row_id() {
    let mut fake = fake();
    let row = real::sent_row_id("1400000000000000777");
    fake.menu("image-emoji", &real::menu_image(&row, 0));
    assert_eq!(fake.last("messages.get"), json!({ "room": real::room(real::GUILD, real::CHANNEL), "message": row }));
    assert_eq!(fake.last("media.get")["url"], "https://cdn.discordapp.com/attachments/1/2/my_cat.png");
    let dialog = fake.slots["dialog"].to_string();
    assert!(!dialog.contains("n:1400"), "the row id never reaches the dialog: {dialog}");
    fake.click("dialog", "srv.0", "");
    assert_eq!(fake.last("discord.add_emoji")["name"], "my_cat");
}

#[test]
fn settings_put_the_last_server_first_name_the_sticker_tag_and_silence_toasts() {
    let mut fake = fake();
    fake.change(json!({ "sticker_tags": "🐱" }));
    fake.menu("image-sticker", &real::menu_image("d:1400000000000000001", 0));
    fake.click("dialog", "srv.1", "");
    let sticker = fake.last("discord.add_sticker");
    assert_eq!(sticker["tags"], "🐱");
    assert!(!sticker["server"].as_str().unwrap().contains(':'), "a bare server: {sticker}");
    assert!(fake.toasts.iter().any(|t| t.starts_with("Successfully cloned")), "{:?}", fake.toasts);
    fake.toasts.clear();
    fake.change(json!({ "toasts": false }));
    fake.menu("image-sticker", &real::menu_image("d:1400000000000000001", 0));
    fake.click("dialog", "srv.0", "");
    assert!(fake.toasts.is_empty(), "{:?}", fake.toasts);
}
