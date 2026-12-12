//! More Stickers in the helper: LINE packs added by their link on the
//! settings page, shown in the picker's tab, and a pick fetched and sent as a
//! picture (or its link).
use ports_harness::{Fake, base64, http_text, ok, words};
use serde_json::json;

const ROOM: &str = "discord:1:2";

fn sticker_meta() -> String {
    json!({ "packageId": 11537, "title": { "en": "Brown & Cony", "ja": "ブラウン" }, "author": { "en": "LINE" },
            "hasAnimation": true, "stickerResourceType": "ANIMATION",
            "stickers": [{ "id": 52002734, "width": 185, "height": 150 }, { "id": 52002735, "width": 185, "height": 150 }] }).to_string()
}

#[test]
fn packs_are_added_shown_and_sent() {
    let mut fake = Fake::new("more-stickers").start();
    assert!(words(&fake.slots["picker.tab"]).contains("No packs yet"));

    // A sticker pack by its store link.
    fake.input(json!({ "kind": "widget", "slot": "settings.page", "id": "#opened", "value": "", "subject": "" }));
    fake.set_widget("settings.page", "link", "https://store.line.me/stickershop/product/11537/en", "");
    fake.click("settings.page", "add", "");
    assert_eq!(fake.waiting("http.fetch")[0]["url"], "https://stickershop.line-scdn.net/stickershop/v1/product/11537/iphone/productInfo.meta");
    fake.finish("http.fetch", http_text(200, &sticker_meta()));
    assert!(words(&fake.slots["settings.page"]).contains("Added Brown & Cony, 2 stickers."));
    assert_eq!(fake.storage["packs"], json!(["line:11537"]));
    assert_eq!(fake.storage["pack.line_11537"]["stickers"][0]["anim"], "https://stickershop.line-scdn.net/stickershop/v1/sticker/52002734/iPhone/sticker_animation@2x.png");
    let tab = fake.slots["picker.tab"].to_string();
    assert!(tab.contains("https://stickershop.line-scdn.net/stickershop/v1/product/11537/LINEStorePC/main.png"), "{tab}");
    assert!(tab.contains("https://stickershop.line-scdn.net/stickershop/v1/sticker/52002734/iPhone/sticker.png"), "{tab}");

    // An emoji pack: its list, then its name from the store page.
    fake.set_widget("settings.page", "link", "https://store.line.me/emojishop/product/5ac1bfd5040ab15980c9b435/en", "");
    fake.click("settings.page", "add", "");
    fake.finish("http.fetch", http_text(200, &json!({ "productId": "5ac1bfd5040ab15980c9b435", "orders": ["001", "002"], "altTexts": { "001": "moon heart eyes", "002": "moon laugh" } }).to_string()));
    assert_eq!(fake.waiting("http.fetch")[0]["url"], "https://store.line.me/emojishop/product/5ac1bfd5040ab15980c9b435/en");
    fake.finish("http.fetch", http_text(200, "<head><meta property=\"og:title\" content=\"Moon &amp; Friends – LINE Emoji | LINE STORE\" /></head>"));
    assert!(words(&fake.slots["settings.page"]).contains("Added Moon & Friends, 2 stickers."));
    // MoreStickers' Add from HTML: the pasted store page names the pack.
    assert!(words(&fake.slots["settings.page"]).contains("Add sticker pack from HTML"));
    fake.set_widget("settings.page", "html", r#"<link rel="canonical" href="https://store.line.me/stickershop/product/11537/en">"#, "");
    fake.click("settings.page", "add.html", "");
    assert_eq!(fake.waiting("http.fetch")[0]["url"], "https://stickershop.line-scdn.net/stickershop/v1/product/11537/iphone/productInfo.meta");
    fake.finish("http.fetch", http_text(200, &sticker_meta()));
    fake.keep_drawings("more-stickers");

    // Picking a sticker fetches its moving picture and sends it as a file.
    fake.click("picker.tab", "view.p0", ROOM);
    fake.click("picker.tab", "s.0", ROOM);
    assert_eq!(fake.waiting("http.fetch")[0]["url"], "https://stickershop.line-scdn.net/stickershop/v1/sticker/52002734/iPhone/sticker_animation@2x.png");
    fake.finish("http.fetch", ok(json!({ "status": 200, "headers": [], "url": "x", "bytes": 4, "body_base64": base64(b"\x89PNG") })));
    let attach = fake.finish("messages.attach", ok(json!(true)));
    assert_eq!(attach, json!({ "room": ROOM, "body": "", "attachments": [{ "name": "52002734.png", "bytes_base64": base64(b"\x89PNG") }] }));
    assert_eq!(fake.storage["recent"][0]["id"], "52002734");

    // A large one goes by its body id, which is let go after.
    fake.change(json!({ "size": "small", "animated": false }));
    fake.click("picker.tab", "s.1", ROOM);
    assert_eq!(fake.waiting("http.fetch")[0]["url"], "https://stickershop.line-scdn.net/stickershop/v1/sticker/52002735/iPhone/sticker.png");
    fake.finish("http.fetch", ok(json!({ "status": 200, "headers": [], "url": "x", "bytes": 2_000_000, "body_id": 77 })));
    assert_eq!(fake.finish("messages.attach", ok(json!(true)))["attachments"][0], json!({ "name": "52002735.png", "body": 77 }));
    assert_eq!(fake.last("http.release"), json!({ "body": 77 }));

    // Links, search, favourites.
    fake.change(json!({ "when_picked": "link" }));
    fake.set_widget("picker.tab", "q", "moon", ROOM);
    assert!(words(&fake.slots["picker.tab"]).contains("Stickers matching “moon”"));
    fake.click("picker.tab", "s.1", ROOM);
    assert_eq!(fake.last("messages.send"), json!({ "room": ROOM, "body": "https://stickershop.line-scdn.net/sticonshop/v1/sticon/5ac1bfd5040ab15980c9b435/iPhone/002.png" }));
    fake.click("picker.tab", "star", ROOM);
    fake.click("picker.tab", "s.0", ROOM);
    assert_eq!(fake.storage["favourites"][0]["title"], "moon heart eyes");

    // Export, and removing a pack.
    fake.click("settings.page", "export", "");
    let saved = fake.finish("files.save", ok(json!({ "saved": true, "name": "MoreStickers.stickerpacks" })));
    assert!(saved["text"].as_str().unwrap().contains("\"stickerPackId\":\"line:11537\""));
    fake.click("settings.page", "remove.0", "");
    assert_eq!(fake.storage["packs"], json!(["line-emoji:5ac1bfd5040ab15980c9b435"]));
    fake.assert_clean();
}

#[test]
fn a_bad_link_says_so() {
    let mut fake = Fake::new("more-stickers").start();
    fake.input(json!({ "kind": "widget", "slot": "settings.page", "id": "#opened", "value": "", "subject": "" }));
    fake.set_widget("settings.page", "link", "https://example.com/stickershop/product/1/en", "");
    fake.click("settings.page", "add", "");
    assert!(words(&fake.slots["settings.page"]).contains("That isn't a LINE store link"));
    fake.set_widget("settings.page", "link", "1", "");
    fake.click("settings.page", "add", "");
    fake.finish("http.fetch", http_text(404, "nope"));
    assert!(words(&fake.slots["settings.page"]).contains("LINE has no pack at that link"));
    fake.assert_clean();
}

#[test]
fn a_sticker_fetched_past_the_click_waits_for_a_click_on_its_toast() {
    let mut fake = Fake::new("more-stickers").start();
    fake.set_widget("settings.page", "link", "https://store.line.me/stickershop/product/11537/en", "");
    fake.click("settings.page", "add", "");
    fake.finish("http.fetch", http_text(200, &sticker_meta()));
    fake.click("picker.tab", "view.p0", ROOM);
    fake.click("picker.tab", "s.0", ROOM);
    // LINE answers after Yapfast's five seconds for a click are over.
    fake.clock_ms += 10_000;
    fake.finish("http.fetch", ok(json!({ "status": 200, "headers": [], "url": "x", "bytes": 4, "body_base64": base64(b"\x89PNG") })));
    assert!(fake.called_with("messages.attach").is_empty(), "nothing sent without a click");
    let toast = fake.last("ui.toast");
    assert_eq!(toast["id"], "send");
    assert!(words(&fake.slots["picker.tab"]).contains("click the toast to send it"));
    fake.input(json!({ "kind": "clicked", "from": "toast", "id": "send" }));
    assert_eq!(fake.finish("messages.attach", ok(json!(true)))["room"], ROOM);
    fake.assert_clean();
}
