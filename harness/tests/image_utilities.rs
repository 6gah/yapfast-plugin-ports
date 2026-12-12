//! Image Utilities in the helper: each row reads its picture, the window
//! shows it with its details, gallery and zoom, saving names the file by its
//! bytes, and every setting changes what it does.
use ports_harness::{Fake, base64, denied, ok, pending, words};
use serde_json::{Value, json};

const ROOM: &str = "discord:111111111111111111:222222222222222222";

fn png(w: u32, h: u32) -> Vec<u8> {
    let mut out = vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13, b'I', b'H', b'D', b'R'];
    out.extend(w.to_be_bytes());
    out.extend(h.to_be_bytes());
    out.extend([8, 6, 0, 0, 0]);
    out
}

fn file(message: &str, index: usize, name: &str) -> Value {
    json!({ "id": format!("{message}:{index}"), "name": name, "bytes": 2048,
            "media": format!("https://cdn.discordapp.com/attachments/2/{message}/{name}?ex=aa&is=bb&hm=cc&width=400&height=300&format=webp") })
}

fn message(id: &str, at: u64, files: Vec<Value>) -> Value {
    json!({ "id": id, "room": ROOM, "body": "", "at": at, "author": { "id": "5", "name": "bo" }, "attachments": files })
}

fn builder() -> ports_harness::Builder {
    Fake::new("image-utilities")
        .answer("messages.get", |_| ok(message("d:9", 90, vec![file("d:9", 0, "cat.webp"), file("d:9", 1, "dog.png")])))
        .answer("media.get", |_| ok(json!({ "bytes": 30, "bytes_base64": base64(&png(1000, 500)) })))
}

fn start() -> Fake {
    let mut fake = builder().start();
    fake.event("room_selected", Some(ROOM), None, true, json!({ "id": ROOM, "name": "general", "network": "discord" }));
    fake
}

fn toasts(fake: &Fake) -> String {
    fake.called_with("ui.toast").iter().map(|c| c.to_string()).collect::<Vec<_>>().join(" ")
}

/// Opens a picture of a message in the window and presses one of its buttons:
/// Copy link, Open link and Save as are the window's, not the picture menu's
/// (Yapfast's own menu has them).
fn from_window(fake: &mut Fake, subject: &str, button: &str) {
    fake.menu("image.view", subject);
    fake.click("dialog", button, "");
}

fn dialog(fake: &Fake) -> Value {
    fake.slots["dialog"].clone()
}

fn image_cell(tree: &Value) -> Value {
    fn find(value: &Value) -> Option<Value> {
        match value {
            Value::Object(map) => {
                if map.get("kind").and_then(Value::as_str) == Some("image") {
                    return Some(value.clone());
                }
                map.values().find_map(find)
            }
            Value::Array(items) => items.iter().find_map(find),
            _ => None,
        }
    }
    find(tree).expect("an image cell")
}

#[test]
fn the_rows_are_the_manifests_and_every_one_has_a_switch() {
    let fake = builder().start();
    let menus = fake.manifest["menus"].as_array().unwrap();
    assert_eq!(menus.len(), 6);
    let image: Vec<&str> = menus.iter().filter(|row| row["target"] == "image").filter_map(|row| row["label"].as_str()).collect();
    assert_eq!(image, ["Image details and gallery"], "Yapfast's own picture menu has Copy link, Open link and Save Image");
    let settings: Vec<&str> = fake.manifest["settings"].as_array().unwrap().iter().filter_map(|s| s["key"].as_str()).collect();
    for row in menus {
        let key = row["when"]["setting"]["setting"].as_str().expect("each row has a switch");
        assert!(settings.contains(&key), "{key}");
        assert!(row["icon"].as_str().is_some_and(|icon| !icon.is_empty()));
    }
    let labels: Vec<&str> = menus.iter().filter_map(|row| row["label"].as_str()).collect();
    for key in ["show_copy_link", "show_open_link", "show_save"] {
        assert!(!settings.contains(&key), "{key} belonged to the picture rows Yapfast has itself");
    }
    for gone in ["Copy Sticker Link", "Open Sticker Link", "Save Sticker As"] {
        assert!(!labels.contains(&gone), "{gone}: Yapfast's own sticker menu has it");
    }
    for label in ["Image details and gallery", "View sticker", "Copy emoji link", "Open emoji link", "View emoji", "Save emoji as"] {
        assert!(labels.contains(&label), "{label}: {labels:?}");
    }
}

#[test]
fn the_windows_copy_link_and_open_link_give_the_clean_address() {
    let mut fake = start();
    from_window(&mut fake, "d:9:0", "copy");
    assert_eq!(fake.last("messages.get"), json!({ "room": ROOM, "message": "d:9" }));
    assert_eq!(
        fake.last("clipboard.write"),
        json!({ "text": "https://cdn.discordapp.com/attachments/2/d:9/cat.webp?ex=aa&is=bb&hm=cc" }),
        "the size and format the proxy was asked for are taken off, the signature stays"
    );
    assert!(toasts(&fake).contains("Link copied"));
    from_window(&mut fake, "d:9:1", "open");
    assert_eq!(fake.last("open.url")["url"], "https://cdn.discordapp.com/attachments/2/d:9/dog.png?ex=aa&is=bb&hm=cc");
    fake.assert_clean();
}

#[test]
fn the_open_room_is_asked_for_when_the_menu_woke_the_plugin() {
    let mut fake = builder().answer("rooms.selected", |_| ok(json!({ "id": ROOM, "name": "general", "network": "discord" }))).start();
    fake.menu("image.view", "d:9:0");
    assert_eq!(fake.last("messages.get")["room"], ROOM);
    fake.assert_clean();
}

#[test]
fn the_window_shows_the_picture_and_its_details() {
    let mut fake = start();
    fake.menu("image.view", "d:9:0");
    let window = dialog(&fake);
    let text = words(&window);
    assert!(text.contains("cat.webp") && text.contains("Source:") && text.contains("1000 \u{d7} 500 px"), "{text}");
    assert!(text.contains("Copy link") && text.contains("Open link") && text.contains("Save as"), "{text}");
    assert_eq!(fake.last("media.get")["url"].as_str().unwrap().split('?').next().unwrap(), "https://cdn.discordapp.com/attachments/2/d:9/cat.webp");
    let cell = image_cell(&window);
    assert!(cell["src"].as_str().unwrap().starts_with("https://cdn.discordapp.com/"));
    assert_eq!((cell["width"].as_u64(), cell["height"].as_u64()), (Some(240), Some(120)), "Yapfast's usual size, the picture's shape");
    assert!(window.to_string().contains("\"zoom\""), "a zoom slider");
    fake.keep_drawings("image-utilities-window");
    fake.click("dialog", "copy", "");
    assert!(fake.last("clipboard.write")["text"].as_str().unwrap().ends_with("hm=cc"));
    fake.click("dialog", "open", "");
    assert!(fake.last("open.url")["url"].as_str().unwrap().ends_with("hm=cc"));
    fake.assert_clean();
}

#[test]
fn resize_zoom_pixels_and_details_each_change_the_window() {
    let mut fake = start();
    fake.change(json!({ "viewer_resize": "original" }));
    fake.menu("image.view", "d:9:0");
    let cell = image_cell(&dialog(&fake));
    assert_eq!((cell["width"].as_u64(), cell["height"].as_u64()), (Some(512), Some(256)), "its own size, kept inside 512 px");
    fake.change(json!({ "viewer_resize": "window" }));
    fake.menu("image.view", "d:9:0");
    assert_eq!(image_cell(&dialog(&fake))["width"], 512);
    fake.change(json!({ "viewer_resize": "none", "pixel_mode": true }));
    fake.menu("image.view", "d:9:0");
    assert_eq!(image_cell(&dialog(&fake))["pixelated"], true);
    fake.set_widget("dialog", "zoom", "1.5", "");
    let cell = image_cell(&dialog(&fake));
    assert_eq!((cell["width"].as_u64(), cell["height"].as_u64()), (Some(360), Some(180)));
    assert!(words(&dialog(&fake)).contains("Zoom"));
    fake.set_widget("dialog", "zoom", "20", "");
    assert_eq!(image_cell(&dialog(&fake))["width"], 512, "never past what Yapfast draws");
    fake.change(json!({ "zoom_mode": false, "details": false }));
    fake.menu("image.view", "d:9:0");
    let text = words(&dialog(&fake));
    assert!(!dialog(&fake).to_string().contains("\"zoom\"") && !text.contains("Source:") && !text.contains("Size:"), "{text}");
    fake.assert_clean();
}

fn history() -> Value {
    ok(json!([
        message("d:12", 120, vec![file("d:12", 0, "new.png")]),
        message("d:9", 90, vec![file("d:9", 0, "cat.webp"), file("d:9", 1, "dog.png")]),
        message("d:7", 70, vec![file("d:7", 0, "mid.gif"), file("d:7", 1, "notes.txt")]),
        message("d:3", 30, vec![file("d:3", 0, "old.jpg")])
    ]))
}

#[test]
fn the_gallery_goes_through_the_conversations_pictures() {
    let mut fake = builder().answer("messages.history", |_| history()).start();
    fake.event("room_selected", Some(ROOM), None, true, json!({ "id": ROOM, "name": "general", "network": "discord" }));
    fake.menu("image.view", "d:9:1");
    assert_eq!(fake.last("messages.history"), json!({ "room": ROOM, "limit": 100 }));
    let text = words(&dialog(&fake));
    assert!(text.contains("Image 4 of 5") && text.contains("dog.png"), "oldest first, notes.txt left out: {text}");
    fake.click("dialog", "next", "");
    assert!(words(&dialog(&fake)).contains("new.png") && words(&dialog(&fake)).contains("Image 5 of 5"));
    assert!(fake.last("media.get")["url"].as_str().unwrap().contains("d:12/new.png"), "its size is read for the new one");
    let before = fake.called_with("ui.open_dialog").len();
    fake.click("dialog", "next", "");
    assert_eq!(fake.called_with("ui.open_dialog").len(), before, "nothing after the last one");
    for _ in 0..4 {
        fake.click("dialog", "prev", "");
    }
    assert!(words(&dialog(&fake)).contains("old.jpg") && words(&dialog(&fake)).contains("Image 1 of 5"));
    fake.keep_drawings("image-utilities-gallery");
    fake.assert_clean();
}

#[test]
fn gallery_settings_filter_and_limit_it() {
    let mut fake = builder().answer("messages.history", |_| history()).start();
    fake.event("room_selected", Some(ROOM), None, true, json!({ "id": ROOM, "name": "general", "network": "discord" }));
    fake.change(json!({ "filter_gif": false, "filter_jpg": false, "gallery_range": "500" }));
    fake.menu("image.view", "d:9:1");
    assert_eq!(fake.last("messages.history")["limit"], 500);
    assert!(words(&dialog(&fake)).contains("Image 2 of 3"), "{}", words(&dialog(&fake)));
    fake.change(json!({ "gallery_mode": false }));
    fake.clear();
    fake.menu("image.view", "d:9:1");
    assert!(fake.called_with("messages.history").is_empty());
    assert!(!dialog(&fake).to_string().contains("\"next\""), "no buttons without the gallery");
    fake.assert_clean();
}

#[test]
fn a_picture_outside_the_range_is_shown_alone() {
    let mut fake = builder().answer("messages.history", |_| ok(json!([message("d:1", 10, vec![file("d:1", 0, "x.png")])]))).start();
    fake.event("room_selected", Some(ROOM), None, true, json!({ "id": ROOM, "name": "general", "network": "discord" }));
    fake.menu("image.view", "d:9:0");
    assert!(words(&dialog(&fake)).contains("cat.webp") && !words(&dialog(&fake)).contains("Image 1 of"));
    fake.assert_clean();
}

#[test]
fn saving_names_the_file_by_its_bytes_and_says_so() {
    let bytes = png(10, 10);
    let encoded = base64(&bytes);
    let mut fake = builder().answer("files.save", |_| pending("save")).start();
    fake.event("room_selected", Some(ROOM), None, true, json!({ "id": ROOM, "name": "general", "network": "discord" }));
    from_window(&mut fake, "d:9:0", "save");
    let sent = fake.last("files.save");
    assert_eq!(sent["name"], "cat.png", "a .webp that is a PNG is saved as .png");
    assert_eq!(sent["bytes_base64"], json!(base64(&png(1000, 500))));
    let _ = encoded;
    fake.finish("files.save", ok(json!({ "saved": true, "name": "cat.png" })));
    assert!(toasts(&fake).contains("Image saved as cat.png"), "{}", toasts(&fake));
    // Cancelled: nothing said.
    fake.clear();
    from_window(&mut fake, "d:9:1", "save");
    fake.finish("files.save", ok(json!({ "saved": false })));
    assert!(!toasts(&fake).contains("saved"));
    fake.assert_clean();
}

#[test]
fn naming_settings_change_the_saved_file() {
    let mut fake = Fake::new("image-utilities")
        .setting("fix_extension", json!(false))
        .setting("save_name_length", json!(2))
        .answer("messages.get", |_| ok(message("d:9", 90, vec![file("d:9", 0, "cat.webp")])))
        .answer("media.get", |_| ok(json!({ "bytes": 30, "bytes_base64": base64(&png(4, 4)) })))
        .answer("files.save", |_| pending("save"))
        .start();
    fake.event("room_selected", Some(ROOM), None, true, json!({ "id": ROOM, "name": "general", "network": "discord" }));
    from_window(&mut fake, "d:9:0", "save");
    assert_eq!(fake.last("files.save")["name"], "ca.webp");
    fake.assert_clean();
}

#[test]
fn the_window_saves_what_it_shows() {
    let mut fake = builder().answer("files.save", |_| pending("save")).start();
    fake.event("room_selected", Some(ROOM), None, true, json!({ "id": ROOM, "name": "general", "network": "discord" }));
    fake.menu("image.view", "d:9:1");
    fake.click("dialog", "save", "");
    assert_eq!(fake.last("files.save")["name"], "dog.png");
    fake.assert_clean();
}

#[test]
fn a_click_gone_stale_keeps_the_file_for_a_fresh_one() {
    let mut fake = builder().answer("files.save", |_| denied("`files.save` needs a recent click")).start();
    fake.event("room_selected", Some(ROOM), None, true, json!({ "id": ROOM, "name": "general", "network": "discord" }));
    from_window(&mut fake, "d:9:0", "save");
    let text = words(&dialog(&fake));
    assert!(text.contains("cat.png is ready") && dialog(&fake).to_string().contains("save_held"), "{text}");
    let calls = fake.called_with("files.save").len();
    fake.click("dialog", "save_held", "");
    assert_eq!(fake.called_with("files.save").len(), calls + 1);
    assert_eq!(fake.last("files.save")["name"], "cat.png");
    fake.assert_clean();
}

#[test]
fn a_picture_too_big_to_read_is_said_not_saved() {
    let mut fake = builder().answer("media.get", |_| denied("that picture is 4.2 MB; a call carries 768 KiB")).start();
    fake.event("room_selected", Some(ROOM), None, true, json!({ "id": ROOM, "name": "general", "network": "discord" }));
    from_window(&mut fake, "d:9:0", "save");
    assert!(fake.called_with("files.save").is_empty());
    assert!(toasts(&fake).contains("Couldn't save the image"), "{}", toasts(&fake));
    // The window still shows it, with the bytes it was told of.
    let text = words(&dialog(&fake));
    assert!(text.contains("2.0 KB") && !text.contains("\u{d7}"), "{text}");
    fake.assert_clean();
}

#[test]
fn stickers_get_a_view_row_and_emojis_the_four() {
    let mut fake = start();
    fake.menu("sticker.view", "749054660769218631");
    assert!(image_cell(&dialog(&fake))["src"].as_str().unwrap().contains("749054660769218631"));
    fake.menu("emoji.copy_link", "kekw:123456789012345678");
    assert_eq!(fake.last("clipboard.write")["text"], "https://cdn.discordapp.com/emojis/123456789012345678.png");
    fake.menu("emoji.view", "a:dance:123456789012345678");
    let window = dialog(&fake);
    assert!(words(&window).contains("dance.gif"), "{}", words(&window));
    assert!(image_cell(&window)["src"].as_str().unwrap().ends_with("123456789012345678.gif"));
    assert!(fake.called_with("messages.get").is_empty(), "they aren't in a message");
    let before = toasts(&fake);
    fake.menu("emoji.open_link", "\u{2764}");
    assert!(toasts(&fake).len() > before.len() && toasts(&fake).contains("no picture"), "a standard emoji has none");
    fake.assert_clean();
}

#[test]
fn errors_are_quiet_and_the_toast_switch_silences_them() {
    let mut fake = builder().answer("messages.get", |_| denied("not here")).start();
    fake.event("room_selected", Some(ROOM), None, true, json!({ "id": ROOM, "name": "general", "network": "discord" }));
    fake.menu("image.view", "d:9:0");
    assert!(toasts(&fake).contains("Couldn't read the picture"));
    assert!(fake.slots.get("dialog").is_none(), "no window for nothing");
    let mut fake = Fake::new("image-utilities")
        .setting("toast", json!(false))
        .answer("messages.get", |_| ok(message("d:9", 1, vec![json!({ "id": "d:9:0", "name": "a.png", "bytes": 1, "media": "discord://nothing" })])))
        .start();
    fake.event("room_selected", Some(ROOM), None, true, json!({ "id": ROOM, "name": "general", "network": "discord" }));
    fake.menu("image.view", "d:9:0");
    fake.menu("image.view", "not a subject");
    assert!(fake.called_with("ui.toast").is_empty(), "nothing said");
    assert!(fake.called_with("clipboard.write").is_empty());
    fake.assert_clean();
}

#[test]
fn a_late_answer_does_not_bring_back_a_closed_window() {
    let mut fake = builder().answer("media.get", |_| pending("bytes")).start();
    fake.event("room_selected", Some(ROOM), None, true, json!({ "id": ROOM, "name": "general", "network": "discord" }));
    fake.menu("image.view", "d:9:0");
    let drawn = fake.called_with("ui.open_dialog").len();
    fake.input(json!({ "kind": "dismissed", "slot": "dialog" }));
    fake.finish("media.get", ok(json!({ "bytes": 30, "bytes_base64": base64(&png(8, 8)) })));
    assert_eq!(fake.called_with("ui.open_dialog").len(), drawn, "the window stays closed");
    fake.assert_clean();
}

#[test]
fn nsfw_media_is_covered_while_the_switch_is_on() {
    let mut fake = Fake::new("image-utilities")
        .answer("rooms.get", |payload| ok(json!({ "id": payload["room"], "name": "x", "network": "discord", "nsfw": payload["room"] == "discord:1:66" })))
        .start();
    assert!(fake.decorate("discord:1:66", "d:1", "5", "", false).get("blur_media").is_none(), "off by default");
    fake.change(json!({ "nsfw_mode": true }));
    assert_eq!(fake.decorate("discord:1:66", "d:2", "5", "", false), json!({ "blur_media": true }));
    assert!(fake.decorate("discord:1:2", "d:3", "5", "", false).get("blur_media").is_none());
    assert!(fake.decorate("discord:@me:9", "d:4", "5", "", false).get("blur_media").is_none(), "a DM isn't age-restricted");
    fake.assert_clean();
}

#[test]
fn the_page_has_its_sections_at_start_up() {
    let fake = Fake::new("image-utilities").start();
    let page = fake.slots["settings.page"].to_string();
    for words in ["Context Menu Settings", "Image Viewer Settings", "Gallery Filter Settings", "Saving", "settings_form", "Reverse Image Search"] {
        assert!(page.contains(words), "{words}: {page}");
    }
    fake.keep_drawings("image-utilities-page");
    fake.assert_clean();
}

#[test]
fn an_animated_emoji_from_the_real_menu_input_is_a_gif() {
    // The host's emoji menu hands the target as `name:id` and the emoji beside it
    // with `animated`: the link, the open and the saved name follow it.
    let mut fake = start();
    let emoji = ports_harness::real::menu_emoji_input("dance", "123456789012345678", true);
    fake.menu_with("emoji.copy_link", "dance:123456789012345678", Some(ROOM), Some(emoji.clone()));
    assert_eq!(fake.last("clipboard.write")["text"], "https://cdn.discordapp.com/emojis/123456789012345678.gif");
    fake.menu_with("emoji.view", "dance:123456789012345678", Some(ROOM), Some(emoji));
    let window = dialog(&fake);
    assert!(words(&window).contains("dance.gif"), "{}", words(&window));
    let still = ports_harness::real::menu_emoji_input("kekw", "123456789012345679", false);
    fake.menu_with("emoji.copy_link", "kekw:123456789012345679", Some(ROOM), Some(still));
    assert_eq!(fake.last("clipboard.write")["text"], "https://cdn.discordapp.com/emojis/123456789012345679.png");
    fake.assert_clean();
}
