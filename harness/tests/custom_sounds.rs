//! Custom Sounds in the helper: nothing is replaced until a sound is switched
//! on, as the original; switched on, Yapfast is told what it plays
//! (`sounds.replace`) at its volume, a file of the person's when Custom, and
//! off puts it back (`sounds.clear`). Export writes the original's file.
use ports_harness::{Fake, ok, words};
use serde_json::json;

#[test]
fn nothing_is_replaced_until_a_sound_is_switched_on() {
    let mut fake = Fake::new("custom-sounds").start();
    assert!(fake.manifest.get("sounds").is_none() && fake.manifest.get("assets").is_none(), "no sound of its own");
    assert!(fake.has("sounds.replace"));
    fake.click("settings.page", "#opened", "");
    let page = words(&fake.slots["settings.page"]);
    for name in ["Message", "Mention", "User Join", "Stream Started", "Import", "Export", "Reset all"] {
        assert!(page.contains(name), "{name}: {page}");
    }
    assert!(fake.called_with("sounds.replace").is_empty());
    fake.keep_drawings("custom-sounds");
    fake.assert_clean();
}

#[test]
fn a_sound_switched_on_plays_at_its_volume_and_off_puts_it_back() {
    let mut fake = Fake::new("custom-sounds").start();
    fake.click("settings.page", "#opened", "");
    fake.set_widget("settings.page", "on.message1", "true", "");
    assert_eq!(fake.last("sounds.replace"), json!({ "event": "message", "volume": 100 }));
    assert_eq!(fake.storage["o.message1"]["enabled"], true);
    fake.set_widget("settings.page", "volume.message1", "40", "");
    assert_eq!(fake.last("sounds.replace"), json!({ "event": "message", "volume": 40 }));
    let page = words(&fake.slots["settings.page"]);
    assert!(page.contains("Sound source") && page.contains("Preview"), "{page}");
    fake.click("settings.page", "preview.message1", "");
    assert_eq!(fake.last("audio.play_builtin"), json!({ "sound": "message" }));
    // Custom with no file yet: the sound is Yapfast's own.
    fake.set_widget("settings.page", "source.message1", "Custom", "");
    assert_eq!(fake.last("sounds.clear"), json!({ "event": "message" }));
    fake.set_widget("settings.page", "on.message1", "false", "");
    assert_eq!(fake.called_with("sounds.clear").len(), 2);
}

#[test]
fn a_custom_file_is_handed_over_as_it_starts() {
    let mut fake = Fake::new("custom-sounds")
        .stored("files", json!([{ "id": "1", "name": "ding.wav", "chunks": 1 }]))
        .stored("file.1.0", json!("UklGRg=="))
        .stored("o.user_join", json!({ "enabled": true, "selectedSound": "custom", "volume": 70, "selectedFileId": "1" }))
        .start();
    assert_eq!(fake.last("sounds.replace"), json!({ "event": "join", "sound_base64": "UklGRg==", "volume": 70 }));
    assert_eq!(fake.called_with("sounds.replace").len(), 1, "only what is on");
    fake.click("settings.page", "#opened", "");
    assert!(words(&fake.slots["settings.page"]).contains("ding.wav"));
    fake.click("settings.page", "preview.user_join", "");
    assert_eq!(fake.last("audio.play"), json!({ "sound_base64": "UklGRg==", "volume": 70 }));
    fake.click("settings.page", "delete.user_join", "");
    assert!(fake.storage.get("file.1.0").is_none_or(|value| value.is_null()));
    assert_eq!(fake.last("sounds.replace"), json!({ "event": "join", "volume": 70 }), "back to its own sound");
}

#[test]
fn upload_new_reads_the_file_and_plays_it() {
    let mut fake = Fake::new("custom-sounds")
        .answer("http.read", |_| ok(json!({ "data_base64": "UklGRgAAAABXQVZF", "offset": 0, "bytes": 12, "eof": true })))
        .start();
    fake.click("settings.page", "#opened", "");
    fake.set_widget("settings.page", "on.mute", "true", "");
    fake.set_widget("settings.page", "source.mute", "Custom", "");
    fake.click("settings.page", "upload.mute", "");
    fake.finish("files.open", ok(json!({ "opened": true, "body": 4, "name": "click.wav", "bytes": 12, "type": "audio/wav" })));
    fake.settle();
    assert_eq!(fake.last("sounds.replace"), json!({ "event": "mute", "sound_base64": "UklGRgAAAABXQVZF", "volume": 100 }));
    assert!(fake.toasts.iter().any(|toast| toast == "File uploaded successfully: click.wav"), "{:?}", fake.toasts);
}

#[test]
fn export_writes_the_originals_file_and_reset_puts_everything_back() {
    let mut fake = Fake::new("custom-sounds")
        .stored("o.stream_started", json!({ "enabled": true, "selectedSound": "default", "volume": 30 }))
        .start();
    fake.click("settings.page", "#opened", "");
    fake.click("settings.page", "export", "");
    let saved = fake.finish("files.save", ok(json!({ "saved": true, "name": "customSounds-settings.json" })));
    assert_eq!(saved["name"], "customSounds-settings.json");
    let file: serde_json::Value = serde_json::from_str(saved["text"].as_str().unwrap()).unwrap();
    assert_eq!(file["overrides"][0]["id"], "stream_started");
    assert_eq!(file["overrides"][0]["volume"], 30);
    fake.click("settings.page", "reset", "");
    assert_eq!(fake.called_with("sounds.clear").len(), 12);
    assert_eq!(fake.storage["o.stream_started"]["enabled"], false);
}
