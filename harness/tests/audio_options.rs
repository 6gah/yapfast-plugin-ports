//! Audio Options in the helper: the settings become `ui.media_options`.
use ports_harness::{Fake, ok, pending};
use serde_json::json;

#[test]
fn starts_with_nothing_set() {
    let fake = Fake::new("audio-options").start();
    assert_eq!(fake.media_options, None);
    assert!(fake.refusals.is_empty(), "{:?}", fake.refusals);
    fake.assert_clean();
}

#[test]
fn each_setting_changes_its_own_field() {
    let mut fake = Fake::new("audio-options").setting("set_speed", json!(true)).start();
    assert_eq!(fake.media_options, Some(json!({ "voice_speed": 1.0 })));
    fake.change(json!({ "voice_speed": 0.75 }));
    assert_eq!(fake.media_options.as_ref().unwrap()["voice_speed"], json!(0.75));
    fake.change(json!({ "loop_sounds": true }));
    assert_eq!(fake.media_options, Some(json!({ "voice_speed": 0.75, "video_loop": true, "voice_loop": true })));
    fake.change(json!({ "loop_sounds": false }));
    assert_eq!(fake.media_options, Some(json!({ "voice_speed": 0.75 })));
    assert!(fake.refusals.is_empty(), "{:?}", fake.refusals);
    fake.assert_clean();
}

#[test]
fn speed_off_takes_it_back_and_loop_alone_sets_only_loop() {
    let mut fake = Fake::new("audio-options").start();
    assert_eq!(fake.media_options, None);
    fake.change(json!({ "loop_sounds": true }));
    assert_eq!(fake.media_options, Some(json!({ "video_loop": true, "voice_loop": true })));
    fake.change(json!({ "set_speed": true }));
    assert_eq!(fake.media_options, Some(json!({ "voice_speed": 1.0, "video_loop": true, "voice_loop": true })));
    fake.change(json!({ "set_speed": false, "loop_sounds": false }));
    assert_eq!(fake.media_options, None);
    assert!(fake.refusals.is_empty());
    fake.assert_clean();
}

#[test]
fn draws_nothing() {
    let fake = Fake::new("audio-options").setting("set_speed", json!(true)).start();
    assert!(fake.slots.is_empty());
    fake.assert_clean();
}

#[test]
fn the_voice_message_menu_copies_the_address_and_saves_the_file() {
    let url = "https://cdn.discordapp.com/attachments/2/1/voice-message.ogg";
    let mut fake = Fake::new("audio-options")
        .answer("rooms.selected", |_| ok(json!({ "id": "discord:10:11", "name": "general", "network": "discord" })))
        .answer("messages.get", move |_| ok(json!({ "id": "d:9", "room": "discord:10:11", "body": "", "at": 1, "author": { "id": "1", "name": "a" }, "attachments": [{ "id": "d:9:0", "name": "voice-message.ogg", "bytes": 4, "media": url }] })))
        .answer("media.get", |_| ok(json!({ "bytes": 4, "bytes_base64": "T2dnUw==" })))
        .answer("clipboard.write", |_| ok(json!(true)))
        .answer("files.save", |_| pending("later"))
        .start();
    assert_eq!(fake.manifest["menus"][0]["target"], "voice_message");
    fake.menu("copy_url", "d:9:0");
    assert_eq!(fake.called_with("clipboard.write"), vec![json!({ "text": url })]);
    fake.menu("download", "d:9:0");
    assert_eq!(fake.called_with("media.get"), vec![json!({ "url": url })]);
    assert_eq!(fake.called_with("files.save"), vec![json!({ "name": "voice-message.ogg", "bytes_base64": "T2dnUw==" })]);
    fake.assert_clean();
}
