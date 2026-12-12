//! Blur NSFW in the helper: rows in an age-restricted channel cover their
//! pictures, others don't, and the settings widen it.
use ports_harness::{Fake, ok, words};
use serde_json::json;

#[test]
fn nsfw_channels_are_covered() {
    let mut fake = Fake::new("blur-nsfw")
        .answer("rooms.get", |payload| ok(json!({ "id": payload["room"], "name": "x", "network": "discord", "nsfw": payload["room"] == "discord:1:66" })))
        .start();
    assert_eq!(fake.decorate("discord:1:66", "d:1", "5", "", false), json!({ "blur_media": true }));
    assert!(fake.decorate("discord:1:2", "d:2", "5", "", false).get("blur_media").is_none());
    assert!(fake.decorate("discord:1:66", "d:3", "5", "", true).get("blur_media").is_none(), "your own aren't covered");
    assert_eq!(fake.called_with("rooms.get").len(), 2, "each room is asked once");
    fake.change(json!({ "ignored": "5 66" }));
    assert!(fake.decorate("discord:1:66", "d:4", "5", "", false).get("blur_media").is_none(), "an ignored channel isn't covered");
    fake.keep_drawings("blur-nsfw");
    fake.assert_clean();
}

#[test]
fn listed_channels_and_dms() {
    let mut fake = Fake::new("blur-nsfw")
        .setting("where", json!("listed"))
        .setting("channels", json!("7, 8"))
        .setting("dms", json!(true))
        .answer("rooms.get", |_| ok(json!({ "id": "x", "name": "x", "network": "discord", "nsfw": false })))
        .start();
    assert_eq!(fake.decorate("discord:1:8", "d:1", "5", "", false), json!({ "blur_media": true }));
    assert_eq!(fake.decorate("discord:@me:9", "d:2", "5", "", false), json!({ "blur_media": true }));
    assert!(fake.decorate("discord:1:9", "d:3", "5", "", false).get("blur_media").is_none());
}

#[test]
fn channels_are_picked_by_name_into_the_settings() {
    let mut fake = Fake::new("blur-nsfw")
        .setting("ignored", json!("5"))
        .answer("rooms.list", |_| ok(json!([
            { "id": "discord:1:66", "name": "art", "network": "discord", "server": "1" },
            { "id": "discord:1:5", "name": "memes", "network": "discord", "server": "1" },
            { "id": "discord:@me:9", "name": "ada", "network": "discord", "dm": true }
        ])))
        .answer("servers.list", |_| ok(json!([{ "id": "1", "name": "Cool Server", "icon": "https://cdn.discordapp.com/icons/1/a.png", "muted": false }])))
        .answer("rooms.get", |_| ok(json!({ "id": "x", "name": "x", "network": "discord", "nsfw": true })))
        .start();
    fake.click("settings.page", "#opened", "");
    let page = words(&fake.slots["settings.page"]);
    assert!(page.contains("Ignored Channels") && page.contains("#memes \u{b7} Cool Server") && page.contains("#art"), "{page}");
    assert!(!page.contains("Also these channels"), "only while the listed choice is on: {page}");
    fake.set_widget("settings.page", "ignored.pick", "#art \u{b7} Cool Server", "");
    fake.click("settings.page", "ignored.add", "");
    assert_eq!(fake.last("settings.set"), json!({ "key": "ignored", "value": "5, 66" }));
    assert!(fake.decorate("discord:1:66", "d:1", "5", "", false).get("blur_media").is_none(), "a picked channel is ignored at once");
    fake.click("settings.page", "ignored.remove.0", "");
    assert_eq!(fake.last("settings.set"), json!({ "key": "ignored", "value": "66" }));
    fake.change(json!({ "where": "listed" }));
    assert!(words(&fake.slots["settings.page"]).contains("Also these channels"));
    fake.keep_drawings("blur-nsfw-page");
    fake.assert_clean();
}

#[test]
fn the_channel_menu_flips_a_channel() {
    let mut fake = Fake::new("blur-nsfw")
        .answer("rooms.get", |payload| ok(json!({ "id": payload["room"], "name": "x", "network": "discord", "nsfw": payload["room"] == "discord:1:66" })))
        .start();
    // An uncovered channel goes on Also these channels, the choice widened.
    fake.menu("channel", "discord:1:2");
    assert_eq!(fake.last("settings.set"), json!({ "key": "channels", "value": "2" }));
    assert_eq!(fake.decorate("discord:1:2", "d:1", "5", "", false), json!({ "blur_media": true }));
    assert_eq!(fake.decorate("discord:1:66", "d:2", "5", "", false), json!({ "blur_media": true }), "age-restricted ones still");
    fake.menu("channel", "discord:1:2");
    assert!(fake.decorate("discord:1:2", "d:3", "5", "", false).get("blur_media").is_none());
    // A covered age-restricted one goes on Ignored Channels.
    fake.menu("channel", "discord:1:66");
    assert_eq!(fake.last("settings.set"), json!({ "key": "ignored", "value": "66" }));
    assert!(fake.decorate("discord:1:66", "d:4", "5", "", false).get("blur_media").is_none());
    assert!(fake.toasts.iter().any(|t| t == "Media here shows without a cover now"), "{:?}", fake.toasts);
}
