//! Moyai in the helper: a moyai in the open conversation plays the sound.
use ports_harness::{Fake, base64, ok};
use serde_json::{Value, json};

const MP3: &str = "https://raw.githubusercontent.com/Equicord/Equibored/main/sounds/moyai/moyai.mp3";
const WAV: &str = "https://raw.githubusercontent.com/Equicord/Equibored/main/sounds/moyai/moyai.wav";

fn recording(url: &str, bytes: usize) -> Value {
    ok(json!({ "status": 200, "headers": [], "url": url, "bytes": bytes, "body_base64": base64(&vec![7u8; bytes]) }))
}

fn message(body: &str) -> serde_json::Value {
    json!({ "id": "m", "room": "discord:1:2", "body": body, "at": 1, "author": { "id": "7", "name": "ada" } })
}

/// Has the recording downloaded, as after the first boom.
fn warm(fake: &mut Fake) {
    fake.command("moyai", json!({}));
    fake.finish("http.fetch", recording(MP3, 1000));
    fake.clear();
}

#[test]
fn the_sound_plays_for_a_moyai() {
    let mut fake = Fake::new("moyai").setting("cooldown", json!(0)).start();
    assert_eq!(fake.manifest["permissions"]["network"], json!(["raw.githubusercontent.com"]));
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({}));
    fake.event("message_create", Some("discord:1:2"), Some("7"), false, message("hello"));
    assert!(fake.called_with("audio.play").is_empty());
    fake.event("message_create", Some("discord:1:2"), Some("7"), false, message("hello 🗿"));
    assert_eq!(fake.last("http.fetch")["url"], MP3, "the original's recording, fetched when it plays");
    assert!(fake.called_with("audio.play").is_empty(), "nothing to play until it is here");
    fake.finish("http.fetch", recording(MP3, 74_000));
    assert_eq!(fake.last("audio.play"), json!({ "sound_base64": base64(&vec![7u8; 74_000]), "volume": 50 }));
    fake.event("message_create", Some("discord:1:9"), Some("7"), false, message("🗿"));
    assert_eq!(fake.called_with("audio.play").len(), 1, "another conversation is quiet");
    fake.event("reaction_add", Some("discord:1:2"), None, false, json!({ "message": "d:1", "key": "🗿", "emoji": "🗿" }));
    assert_eq!(fake.called_with("audio.play").len(), 2);
    fake.command("moyai", json!({}));
    assert_eq!(fake.called_with("audio.play").len(), 3);
    assert_eq!(fake.called_with("http.fetch").len(), 1, "fetched once, kept");
    fake.assert_clean();
}

#[test]
fn the_pause_keeps_it_from_firing_twice() {
    let mut fake = Fake::new("moyai").setting("cooldown", json!(2)).start();
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({}));
    fake.event("message_create", Some("discord:1:2"), Some("7"), false, message("🗿"));
    fake.finish("http.fetch", recording(MP3, 1000));
    fake.event("message_create", Some("discord:1:2"), Some("7"), false, message("🗿"));
    assert_eq!(fake.called_with("audio.play").len(), 1);
}

/// The HD recording, 776,686 bytes, is more than one answer carries: Yapfast
/// keeps it (`body_id`) and `audio.play` plays it from there, as the original
/// plays `moyai.wav`. A kept body that went is downloaded again.
#[test]
fn hd_plays_the_wav_from_the_body_yapfast_kept() {
    let mut fake = Fake::new("moyai").setting("quality", json!("HD")).start();
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({}));
    fake.event("message_create", Some("discord:1:2"), Some("7"), false, message("🗿"));
    assert_eq!(fake.last("http.fetch")["url"], WAV);
    fake.finish("http.fetch", ok(json!({ "status": 200, "headers": [], "url": WAV, "bytes": 776_686, "body_id": 9 })));
    assert_eq!(fake.last("audio.play"), json!({ "body": 9, "volume": 50 }));
    assert_eq!(fake.called_with("http.fetch").len(), 1, "the normal recording isn't asked for");
}

#[test]
fn a_kept_hd_body_that_went_is_downloaded_again() {
    let mut fake = Fake::new("moyai")
        .setting("quality", json!("HD"))
        .answer("audio.play", |_| json!({ "error": { "message": "no answer is kept as body 9" } }))
        .start();
    fake.command("moyai", json!({}));
    fake.finish("http.fetch", ok(json!({ "status": 200, "headers": [], "url": WAV, "bytes": 776_686, "body_id": 9 })));
    assert_eq!(fake.called_with("http.fetch").len(), 2, "asked again");
}

#[test]
fn a_hd_recording_that_fits_plays_as_it_is() {
    let mut fake = Fake::new("moyai").setting("quality", json!("HD")).start();
    fake.command("moyai", json!({}));
    fake.finish("http.fetch", recording(WAV, 400_000));
    assert_eq!(fake.last("audio.play")["sound_base64"].as_str().unwrap().len(), base64(&vec![7u8; 400_000]).len());
}

#[test]
fn one_boom_for_each_moyai_up_to_ten() {
    let mut fake = Fake::new("moyai").start();
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({}));
    fake.event("message_create", Some("discord:1:2"), Some("7"), false, message("🗿🗿🗿"));
    fake.finish("http.fetch", recording(MP3, 1000));
    assert_eq!(fake.called_with("audio.play").len(), 1);
    for n in 2..=3 {
        fake.tick("boom");
        assert_eq!(fake.called_with("audio.play").len(), n);
    }
    fake.tick("boom");
    assert_eq!(fake.called_with("audio.play").len(), 3, "no more than the message had");
}

#[test]
fn it_can_stay_quiet_in_the_background() {
    let mut fake = Fake::new("moyai").setting("unfocused", json!(false)).start();
    warm(&mut fake);
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({}));
    fake.event("app_focus", None, None, false, json!({ "focused": false }));
    fake.event("message_create", Some("discord:1:2"), Some("7"), false, message("🗿"));
    assert!(fake.called_with("audio.play").is_empty(), "the window is in the background");
    fake.event("app_focus", None, None, false, json!({ "focused": true }));
    fake.event("message_create", Some("discord:1:2"), Some("7"), false, message("🗿"));
    assert_eq!(fake.called_with("audio.play").len(), 1);
}

#[test]
fn blocked_people_are_ignored_and_the_page_is_grouped() {
    let mut fake = Fake::new("moyai")
        .answer("people.blocked", |_| ports_harness::ok(json!([{ "id": "66", "name": "Troll" }])))
        .start();
    warm(&mut fake);
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({}));
    let blocked = json!({ "id": "m", "room": "discord:1:2", "body": "🗿", "at": 1, "author": { "id": "66", "name": "troll" } });
    fake.event("message_create", Some("discord:1:2"), Some("66"), false, blocked);
    assert!(fake.called_with("audio.play").is_empty(), "a blocked person's moyai is quiet");
    fake.event("message_create", Some("discord:1:2"), Some("7"), false, message("🗿"));
    assert_eq!(fake.called_with("audio.play").len(), 1);
    fake.input(json!({ "kind": "widget", "slot": "settings.page", "id": "#opened", "value": "", "subject": "" }));
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("\"Moyai\"") && page.contains("ignore_blocked") && page.contains("Added in this port"), "{page}");
    fake.keep_drawings("moyai-page");
    fake.assert_clean();
}
