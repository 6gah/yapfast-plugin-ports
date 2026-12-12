//! Keyboard Sounds in the helper: the original's OperaGX and osu! packs are fetched from Equibored
//! and played as sound bytes on `key_down`, as `index.ts`'s `keydown` listener does: a held key
//! once, ignored keys skipped unless the pack allows them, and the pack's Backspace, Caps Lock,
//! Enter and arrow sounds where it has them.
use ports_harness::{Fake, base64, ok};
use serde_json::{Value, json};

const BASE: &str = "https://raw.githubusercontent.com/Equicord/Equibored/main/sounds/keyboardSounds";

fn sound(url: &str) -> Value {
    let body = format!("sound of {url}");
    ok(json!({ "status": 200, "headers": [], "url": url, "bytes": body.len(), "body_base64": base64(body.as_bytes()) }))
}

/// Answers every download that is waiting; returns the addresses asked for.
fn download(fake: &mut Fake) -> Vec<String> {
    let mut asked = Vec::new();
    while let Some(request) = fake.waiting("http.fetch").first().cloned() {
        let url = request["url"].as_str().unwrap().to_owned();
        fake.finish("http.fetch", sound(&url));
        asked.push(url);
    }
    asked
}

/// A key going down, named as the web names it (`key` only for a key that types nothing).
fn down(fake: &mut Fake, code: &str, key: Option<&str>, repeat: bool) {
    let mut payload = json!({ "code": code, "repeat": repeat });
    if let Some(key) = key {
        payload["key"] = json!(key);
    }
    fake.event("key_down", None, None, false, payload);
}

fn up(fake: &mut Fake, code: &str) {
    fake.event("key_up", None, None, false, json!({ "code": code, "repeat": false }));
}

/// A key pressed and let go.
fn press(fake: &mut Fake, code: &str, key: Option<&str>) {
    down(fake, code, key, false);
    up(fake, code);
}

fn plays(fake: &Fake) -> usize {
    fake.called_with("audio.play").len()
}

fn played(fake: &Fake) -> String {
    let sent = fake.last("audio.play");
    let bytes = ports_harness::unbase64(sent["sound_base64"].as_str().expect("sound bytes"));
    String::from_utf8(bytes).unwrap()
}

#[test]
fn the_operagx_pack_is_fetched_and_keys_play_its_files() {
    let mut fake = Fake::new("keyboard-sounds").start();
    assert_eq!(fake.manifest["permissions"]["capabilities"], json!(["keys.read", "audio.play", "network"]));
    assert_eq!(fake.manifest["permissions"]["network"], json!(["raw.githubusercontent.com"]));
    let asked = download(&mut fake);
    let want: Vec<String> = ["click1.wav", "click2.wav", "click3.wav", "backspace.wav"].iter().map(|f| format!("{BASE}/operagx/{f}")).collect();
    assert_eq!(asked, want, "the files of packs.ts's operagx pack, as it starts");
    press(&mut fake, "KeyH", None);
    assert!(played(&fake).contains("/operagx/click"));
    assert_eq!(fake.last("audio.play")["volume"], 100);
    press(&mut fake, "Backspace", Some("Backspace"));
    assert!(played(&fake).ends_with("/operagx/backspace.wav"));
    press(&mut fake, "Enter", Some("Enter"));
    assert!(played(&fake).contains("/operagx/click"), "no Enter sound in this pack: a click");
    assert_eq!(plays(&fake), 3);
    // Ignored keys, and OperaGX allows none of them.
    for (code, key) in [("ShiftLeft", "Shift"), ("CapsLock", "CapsLock"), ("ArrowUp", "ArrowUp"), ("ControlRight", "Control"), ("MetaLeft", "Meta"), ("AudioVolumeUp", "AudioVolumeUp")] {
        press(&mut fake, code, Some(key));
    }
    assert_eq!(plays(&fake), 3, "ignored keys say nothing");
    fake.assert_clean();
}

#[test]
fn a_held_key_sounds_once_until_it_comes_up() {
    let mut fake = Fake::new("keyboard-sounds").start();
    download(&mut fake);
    down(&mut fake, "KeyA", None, false);
    down(&mut fake, "KeyA", None, true);
    down(&mut fake, "KeyA", None, true);
    assert_eq!(plays(&fake), 1, "the repeats of a held key are one sound");
    down(&mut fake, "KeyB", None, false);
    assert_eq!(plays(&fake), 2, "another key while one is held sounds");
    up(&mut fake, "KeyA");
    down(&mut fake, "KeyA", None, false);
    assert_eq!(plays(&fake), 3, "pressed again after it came up");
    // A key whose up never came (let go in another app) is still down, as the original's set is.
    down(&mut fake, "KeyB", None, false);
    assert_eq!(plays(&fake), 3);
}

#[test]
fn the_osu_pack_has_its_own_caps_enter_arrow_and_delete_sounds() {
    let mut fake = Fake::new("keyboard-sounds").setting("sound", json!("osu")).setting("volume", json!(40)).start();
    let asked = download(&mut fake);
    assert_eq!(asked.len(), 8);
    assert!(asked.iter().all(|url| url.starts_with(&format!("{BASE}/osu/"))));
    press(&mut fake, "KeyH", None);
    assert!(played(&fake).contains("/osu/key-press-"));
    assert_eq!(fake.last("audio.play")["volume"], 40);
    press(&mut fake, "Backspace", Some("Backspace"));
    assert!(played(&fake).ends_with("/osu/key-delete.mp3"));
    press(&mut fake, "CapsLock", Some("CapsLock"));
    assert!(played(&fake).ends_with("/osu/key-caps.mp3"), "allowedIgnored lets Caps Lock sound");
    press(&mut fake, "Enter", Some("Enter"));
    assert!(played(&fake).ends_with("/osu/key-confirm.mp3"));
    for arrow in ["ArrowUp", "ArrowRight", "ArrowLeft", "ArrowDown"] {
        let before = plays(&fake);
        press(&mut fake, arrow, Some(arrow));
        assert_eq!(plays(&fake), before + 1, "{arrow}");
        assert!(played(&fake).ends_with("/osu/key-movement.mp3"), "{arrow}");
    }
    let before = plays(&fake);
    press(&mut fake, "ShiftLeft", Some("Shift"));
    press(&mut fake, "MediaPlayPause", Some("MediaPlayPause"));
    assert_eq!(plays(&fake), before, "the ignored keys osu! doesn't allow");
    // Choosing the other pack fetches it.
    fake.change(json!({ "sound": "operagx" }));
    assert_eq!(download(&mut fake).len(), 4);
    press(&mut fake, "KeyS", None);
    assert!(played(&fake).contains("/operagx/click"));
    press(&mut fake, "CapsLock", Some("CapsLock"));
    assert!(played(&fake).contains("/operagx/click"), "Caps Lock is ignored in OperaGX: nothing new played");
}

#[test]
fn a_failed_download_says_so_and_plays_nothing() {
    let mut fake = Fake::new("keyboard-sounds").start();
    while !fake.waiting("http.fetch").is_empty() {
        fake.finish("http.fetch", ports_harness::http_text(404, "no"));
    }
    press(&mut fake, "KeyH", None);
    assert!(fake.called_with("audio.play").is_empty());
    assert!(fake.methods().iter().any(|m| m.starts_with("ui.")), "{:?}", fake.methods());
}

/// Each file is loaded once (`audio.load`), as the original's players preload theirs, and a key plays
/// it by the name the host answered, with no bytes; Backspace's own sound by its own name.
#[test]
fn each_sound_is_loaded_once_and_a_key_plays_it_by_name() {
    let mut fake = Fake::new("keyboard-sounds")
        .answer("audio.load", |payload| {
            let bytes = ports_harness::unbase64(payload["sound_base64"].as_str().expect("the file"));
            let name = if String::from_utf8(bytes).unwrap().ends_with("backspace.wav") { "b" } else { "c" };
            ok(json!({ "sound": name.repeat(64), "duration_ms": 30 }))
        })
        .start();
    download(&mut fake);
    assert_eq!(fake.called_with("audio.load").len(), 4, "the pack's four files, once each");
    press(&mut fake, "KeyH", None);
    let sent = fake.last("audio.play");
    assert_eq!(sent["sound"], json!("c".repeat(64)));
    assert!(sent.get("sound_base64").is_none(), "no bytes once loaded: {sent}");
    press(&mut fake, "Backspace", Some("Backspace"));
    assert_eq!(fake.last("audio.play")["sound"], json!("b".repeat(64)));
    assert_eq!(fake.called_with("audio.load").len(), 4, "a press loads nothing again");
    fake.assert_clean();
}
