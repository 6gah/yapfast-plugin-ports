//! Reverse Image Search in the helper: a picture's row lists the engines that
//! are on, a click opens one (or all), and the row can go straight to one.
use ports_harness::{Fake, ok, words};
use serde_json::json;

const ROOM: &str = "discord:111111111111111111:222222222222222222";
const CAT: &str = "https://cdn.discordapp.com/attachments/2/3/cat.png?ex=1&is=2&hm=3";
const CAT_ENCODED: &str = "https%3A%2F%2Fcdn.discordapp.com%2Fattachments%2F2%2F3%2Fcat.png%3Fex%3D1%26is%3D2%26hm%3D3";

fn fake() -> ports_harness::Builder {
    Fake::new("reverse-image-search")
        .answer("servers.list", |_| ok(json!([{ "id": "111111111111111111", "name": "Cats", "icon": "https://cdn.discordapp.com/icons/111111111111111111/abc.png", "muted": false }])))
        .answer("people.get", |payload| match payload["person"].as_str() {
            Some("175928847299117063") => ok(json!({ "id": "175928847299117063", "name": "ada", "display_name": "Ada",
                "avatar": "https://cdn.discordapp.com/avatars/175928847299117063/abc.webp?size=128" })),
            _ => ok(json!({ "id": "999", "name": "nobody" })),
        })
        .answer("messages.get", |_| {
        ok(json!({ "id": "d:9", "room": ROOM, "body": "", "at": 1, "author": { "id": "5", "name": "bo" },
            "attachments": [
                { "id": "d:9:0", "name": "notes.txt", "bytes": 20, "media": "https://cdn.discordapp.com/attachments/2/4/notes.txt" },
                { "id": "d:9:1", "name": "cat.png", "bytes": 2000, "media": CAT }
            ] }))
    })
}

#[test]
fn the_engines_are_offered_and_opened() {
    let mut fake = fake()
        .setting("tracemoe", json!(true))
        .setting("custom", json!([{ "name": "Mine", "url": "https://mine.test/find/{raw}", "on": true }, { "name": "Off", "url": "https://off.test/?u=", "on": false }]))
        .start();
    // Its settings page is drawn, the manifest's form in sections.
    let page = &fake.slots["settings.page"];
    assert!(words(page).contains("Your own engines") && page.to_string().contains("settings_form"), "{page}");
    fake.event("room_selected", Some(ROOM), None, true, json!({ "id": ROOM, "name": "general", "network": "discord" }));
    fake.menu("image", "d:9:1");
    let shown = words(&fake.slots["dialog"]);
    for name in ["Google", "Yandex", "SauceNAO", "IQDB", "Bing", "TinEye", "ImgOps", "trace.moe", "Mine", "All"] {
        assert!(shown.contains(name), "{name} in {shown}");
    }
    assert!(!shown.contains("Baidu") && !shown.contains("Off"), "{shown}");
    fake.keep_drawings("reverse-image-search");
    fake.click("dialog", "engine.0", ROOM);
    assert_eq!(fake.last("open.url"), json!({ "url": format!("https://lens.google.com/uploadbyurl?url={CAT_ENCODED}") }));
    // The custom engine, in the list after the built-in ones.
    fake.click("dialog", "engine.8", ROOM);
    assert_eq!(fake.last("open.url"), json!({ "url": format!("https://mine.test/find/{CAT}") }));
    fake.clear();
    fake.click("dialog", "engine.all", ROOM);
    assert_eq!(fake.called_with("open.url").len(), 9);
    fake.assert_clean();
}

#[test]
fn the_row_can_go_straight_to_one_or_all() {
    // Woken by the menu, with no room seen yet: it asks which is open.
    let mut fake = fake()
        .setting("row", json!("yandex"))
        .answer("rooms.selected", |_| ok(json!({ "id": ROOM, "name": "general", "network": "discord", "server": "111111111111111111" })))
        .start();
    fake.menu("image", "d:9:1");
    assert_eq!(fake.last("messages.get"), json!({ "room": ROOM, "message": "d:9" }));
    assert_eq!(fake.last("open.url"), json!({ "url": format!("https://yandex.com/images/search?rpt=imageview&url={CAT_ENCODED}") }));
    assert!(!fake.slots.contains_key("dialog"));

    fake.change(json!({ "row": "all", "bing": false }));
    fake.clear();
    fake.menu("sticker", "749054660769218631");
    let opened = fake.called_with("open.url");
    assert_eq!(opened.len(), 6, "{opened:?}");
    assert!(opened[0]["url"].as_str().unwrap().ends_with("stickers%2F749054660769218631.png%3Fsize%3D320"));

    // A server's icon, from the server list.
    fake.clear();
    fake.menu("server", "111111111111111111");
    let opened = fake.called_with("open.url");
    assert_eq!(opened.len(), 6, "{opened:?}");
    assert!(opened[0]["url"].as_str().unwrap().ends_with("icons%2F111111111111111111%2Fabc.png%3Fsize%3D1024"), "{opened:?}");

    // A person's avatar, at its biggest as a PNG.
    fake.clear();
    fake.menu("avatar", "175928847299117063");
    let opened = fake.called_with("open.url");
    assert_eq!(opened.len(), 6, "{opened:?}");
    assert!(opened[0]["url"].as_str().unwrap().ends_with("avatars%2F175928847299117063%2Fabc.png%3Fsize%3D1024"), "{opened:?}");
    // A reaction's custom emoji (ImageUtilities' Custom Emojis place).
    fake.clear();
    fake.menu("emoji", "kekw:123456789012345678");
    let opened = fake.called_with("open.url");
    assert_eq!(opened.len(), 6, "{opened:?}");
    assert!(opened[0]["url"].as_str().unwrap().ends_with("emojis%2F123456789012345678.png"), "{opened:?}");
    // Someone Yapfast has no avatar of: said.
    fake.clear();
    fake.menu("avatar", "999");
    assert!(fake.called_with("open.url").is_empty());
    assert!(fake.toasts.last().unwrap().contains("no picture"), "{:?}", fake.toasts);

    // Nothing on: said, nothing opened.
    let off: serde_json::Map<String, serde_json::Value> =
        ["google_lens", "yandex", "saucenao", "iqdb", "tineye", "imgops"].iter().map(|k| (k.to_string(), json!(false))).collect();
    fake.change(serde_json::Value::Object(off));
    fake.clear();
    fake.menu("image", "d:9:1");
    assert!(fake.called_with("open.url").is_empty());
    assert!(fake.toasts.iter().any(|t| t.contains("No search engine is on")));
    fake.assert_clean();
}

#[test]
fn a_late_open_is_offered_as_a_list_to_click() {
    // The server list answered after the click had gone stale: Yapfast
    // refuses the open, and the engines are offered to click instead.
    let mut fake = fake()
        .setting("row", json!("all"))
        .answer("open.url", |_| ports_harness::denied("`open.url` needs a recent click"))
        .start();
    fake.menu("server", "111111111111111111");
    assert_eq!(fake.called_with("open.url").len(), 1, "it stops at the first refusal");
    let shown = words(&fake.slots["dialog"]);
    assert!(shown.contains("Google") && shown.contains("Cats's icon"), "{shown}");
    fake.assert_clean();
}
