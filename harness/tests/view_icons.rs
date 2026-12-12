//! View icons in the helper: each row asks for its picture, the window shows it,
//! its buttons open and copy the full-size link, and every setting changes it.
use ports_harness::{Fake, ok, words};
use serde_json::json;

const ROOM: &str = "discord:111111111111111111:222222222222222222";
fn toasts(fake: &Fake) -> String {
    fake.called_with("ui.toast").iter().map(|c| c.to_string()).collect::<Vec<_>>().join(" ")
}

const AVATAR: &str = "https://cdn.discordapp.com/avatars/5/abc.png?size=128";

fn fake() -> Fake {
    Fake::new("view-icons")
        .answer("people.get", |_| ok(json!({ "id": "5", "name": "ada", "display_name": "Ada", "avatar": AVATAR })))
        .answer("people.member", |_| ok(json!({ "id": "5", "name": "ada", "avatar": "https://cdn.discordapp.com/guilds/1/users/5/avatars/a_srv.webp?size=128" })))
        .answer("people.profile", |_| ok(json!({ "id": "5", "name": "ada", "accent": 0x5865f2, "banner": "https://cdn.discordapp.com/banners/5/ban.png?size=600" })))
        .answer("servers.list", |_| ok(json!([{ "id": "111111111111111111", "name": "Den", "icon": "https://cdn.discordapp.com/icons/111111111111111111/ic.png?size=64" }, { "id": "9", "name": "Bare" }])))
        .start()
}

#[test]
fn avatar_window_and_buttons() {
    let mut fake = fake();
    fake.menu("avatar", "5");
    let window = fake.slots["dialog"].clone();
    let text = window.to_string();
    assert!(text.contains("Ada's avatar") && text.contains("avatars/5/abc.webp?size=512"), "{text}");
    assert!(words(&window).contains("Opens as WEBP, 4096 px"), "{}", words(&window));
    // The picture is asked for at 512 px and shown in a 512 px cell, not the 240 x 135 default.
    let picture = &window["rows"][1]["cells"][0];
    assert_eq!((picture["width"].clone(), picture["height"].clone()), (json!(512), json!(512)), "{window}");
    assert!(picture["src"].as_str().is_some_and(|src| src.ends_with("abc.webp?size=512")), "{picture}");
    fake.keep_drawings("view-icons-avatar");
    fake.click("dialog", "open", "");
    assert_eq!(fake.last("open.url"), json!({ "url": "https://cdn.discordapp.com/avatars/5/abc.webp?size=4096" }));
    fake.click("dialog", "copy", "");
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "https://cdn.discordapp.com/avatars/5/abc.webp?size=4096" }));
    fake.assert_clean();
}

#[test]
fn settings_change_the_link() {
    let mut fake = fake();
    fake.change(json!({ "format": "jpg", "full_size": false, "size": "256" }));
    fake.menu("avatar", "5");
    fake.click("dialog", "open", "");
    assert_eq!(fake.last("open.url")["url"], "https://cdn.discordapp.com/avatars/5/abc.jpg?size=256");
    assert!(words(&fake.slots["dialog"]).contains("JPG, 256 px"));
    fake.change(json!({ "details": false }));
    fake.menu("avatar", "5");
    assert!(!words(&fake.slots["dialog"]).contains("Opens as"));
    fake.assert_clean();
}

#[test]
fn animated_format_applies_to_moving_pictures() {
    let mut fake = Fake::new("view-icons")
        .setting("animated_format", json!("gif"))
        .answer("people.get", |_| ok(json!({ "id": "5", "name": "ada", "avatar": "https://cdn.discordapp.com/avatars/5/a_x.webp?size=128" })))
        .start();
    fake.menu("avatar", "5");
    fake.click("dialog", "copy", "");
    assert_eq!(fake.last("clipboard.write")["text"], "https://cdn.discordapp.com/avatars/5/a_x.gif?size=4096");
    fake.assert_clean();
}

#[test]
fn click_modes() {
    let mut fake = fake();
    fake.change(json!({ "click": "browser" }));
    fake.menu("avatar", "5");
    assert_eq!(fake.last("open.url")["url"], "https://cdn.discordapp.com/avatars/5/abc.webp?size=4096");
    assert!(!fake.slots.contains_key("dialog"));
    fake.change(json!({ "click": "copy" }));
    fake.menu("icon", "111111111111111111");
    assert_eq!(fake.last("clipboard.write")["text"], "https://cdn.discordapp.com/icons/111111111111111111/ic.webp?size=4096");
    assert!(!fake.slots.contains_key("dialog"));
    fake.assert_clean();
}

#[test]
fn server_icon_and_missing_icon() {
    let mut fake = fake();
    fake.menu("icon", "111111111111111111");
    assert!(fake.slots["dialog"].to_string().contains("Den's icon"));
    fake.slots.remove("dialog");
    fake.clear();
    fake.menu("icon", "9");
    assert!(!fake.slots.contains_key("dialog"));
    fake.assert_clean();
}

#[test]
fn server_avatar_needs_a_server_and_a_different_picture() {
    let mut fake = fake();
    fake.event("room_selected", Some(ROOM), None, true, json!({}));
    fake.menu("server_avatar", "5");
    assert!(fake.slots["dialog"].to_string().contains("Ada's server avatar"));
    fake.click("dialog", "copy", "");
    assert_eq!(fake.last("clipboard.write")["text"], "https://cdn.discordapp.com/guilds/1/users/5/avatars/a_srv.webp?size=4096");
    fake.assert_clean();

    // The server shows the same picture as everywhere: no server avatar.
    let mut same = Fake::new("view-icons")
        .answer("people.get", |_| ok(json!({ "id": "5", "name": "ada", "avatar": AVATAR })))
        .answer("people.member", |_| ok(json!({ "id": "5", "name": "ada", "avatar": AVATAR })))
        .start();
    same.event("room_selected", Some(ROOM), None, true, json!({}));
    same.menu("server_avatar", "5");
    assert!(!same.slots.contains_key("dialog"));
    assert!(toasts(&same).contains("no server avatar"), "{}", toasts(&same));
    same.assert_clean();

    // In a DM there is no server.
    let mut dm = fake_dm();
    dm.event("room_selected", Some("discord:@me:7"), None, true, json!({}));
    dm.menu("server_avatar", "5");
    assert!(!dm.slots.contains_key("dialog"));
    assert!(dm.called_with("people.member").is_empty());
    dm.assert_clean();
}

fn fake_dm() -> Fake {
    Fake::new("view-icons").answer("people.get", |_| ok(json!({ "id": "5", "name": "ada", "avatar": AVATAR }))).start()
}

#[test]
fn banner_and_its_colour() {
    // Default: the colour only when there is no banner picture.
    let mut fake = fake();
    fake.menu("banner", "5");
    let text = fake.slots["dialog"].to_string();
    assert!(text.contains("ada's banner") && text.contains("banners/5/ban.webp?size=512") && text.contains("\"height\":205") && text.contains("\"width\":512") && !text.contains("#5865f2"), "{text}");
    fake.change(json!({ "banner_colour": "always" }));
    fake.menu("banner", "5");
    let text = fake.slots["dialog"].to_string();
    assert!(text.contains("#5865f2") && text.contains("banners/5/ban.webp"), "{text}");
    fake.keep_drawings("view-icons-banner");
    fake.click("dialog", "copy_colour", "");
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "#5865f2" }));

    let mut bare = Fake::new("view-icons").answer("people.profile", |_| ok(json!({ "id": "5", "name": "ada", "accent": 0x5865f2 }))).start();
    bare.menu("banner", "5");
    let text = bare.slots["dialog"].to_string();
    assert!(text.contains("banner colour") && text.contains("#5865f2") && !text.contains("Open full size"), "{text}");
    bare.change(json!({ "banner_colour": "never" }));
    bare.slots.remove("dialog");
    bare.menu("banner", "5");
    assert!(!bare.slots.contains_key("dialog"));
    assert!(toasts(&bare).contains("no banner"));
    fake.assert_clean();
    bare.assert_clean();
}

#[test]
fn quiet_when_it_fails_or_toasts_are_off() {
    let mut failing = Fake::new("view-icons").answer("people.get", |_| json!({ "denied": { "reason": "no" } })).start();
    failing.menu("avatar", "5");
    assert!(!failing.slots.contains_key("dialog"));
    assert!(toasts(&failing).contains("Couldn't read"), "said once, quietly");
    failing.assert_clean();

    let mut quiet = Fake::new("view-icons").setting("toast", json!(false)).answer("people.get", |_| ok(json!({ "id": "5", "name": "ada" }))).start();
    quiet.menu("avatar", "5");
    assert!(!quiet.slots.contains_key("dialog") && quiet.called_with("ui.toast").is_empty());
    quiet.assert_clean();
}

#[test]
fn starts_with_no_settings_and_draws_its_page() {
    let fake = Fake::new("view-icons").start();
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("Picture") && page.contains("show_icon") && page.contains("banner_colour"), "{page}");
    fake.assert_clean();
}
