//! Animalese in the helper: the original's 30 samples are fetched one after
//! another from Equibored when it starts, and a message in the open room plays
//! as one WAV made of them, as Equicord's Animalese makes its buffer.
use ports_harness::{Fake, base64, ok, unbase64};
use serde_json::{Value, json};

const BASE: &str = "https://raw.githubusercontent.com/Equicord/Equibored/main/sounds/animalese";

/// A sample whose every value is its number, so a babble shows which played.
fn sample_wav(number: i16) -> Vec<u8> {
    let pcm: Vec<u8> = std::iter::repeat_n(number * 100, 11_324).flat_map(i16::to_le_bytes).collect();
    let mut file = Vec::new();
    file.extend(b"RIFF");
    file.extend((36 + pcm.len() as u32).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16u32.to_le_bytes());
    file.extend(1u16.to_le_bytes());
    file.extend(1u16.to_le_bytes());
    file.extend(44_100u32.to_le_bytes());
    file.extend(88_200u32.to_le_bytes());
    file.extend(2u16.to_le_bytes());
    file.extend(16u16.to_le_bytes());
    file.extend(b"data");
    file.extend((pcm.len() as u32).to_le_bytes());
    file.extend(pcm);
    file
}

/// Equibored as the plugin fetches it: `<BASE>/<quality>/soundNN.wav`.
fn equibored(request: &Value) -> Value {
    let url = request["url"].as_str().unwrap_or_default();
    let Some(number) = url.strip_prefix(BASE).and_then(|rest| rest.rsplit_once("/sound")).and_then(|(_, n)| n.strip_suffix(".wav")?.parse::<i16>().ok()) else {
        return ok(json!({ "status": 404, "headers": [], "url": url, "bytes": 0, "body_base64": "" }));
    };
    let file = sample_wav(number);
    ok(json!({ "status": 200, "headers": [["content-type", "audio/wav"]], "url": url, "bytes": file.len(), "body_base64": base64(&file) }))
}

fn message(body: &str) -> Value {
    json!({ "id": "d:1", "room": "discord:1:2", "body": body, "body_raw": body, "at": 1, "author": { "id": "7", "name": "ada" } })
}

/// The played sound's rate and samples.
fn played(fake: &Fake) -> (u32, Vec<i16>) {
    let file = unbase64(fake.last("audio.play")["sound_base64"].as_str().unwrap());
    assert_eq!(&file[..4], b"RIFF");
    let rate = u32::from_le_bytes(file[24..28].try_into().unwrap());
    (rate, file[44..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect())
}

#[test]
fn the_originals_samples_are_fetched_one_after_another() {
    let mut fake = Fake::new("animalese").start();
    let first = fake.waiting("http.fetch");
    assert_eq!(first.len(), 1, "one at a time, as the original awaits each");
    assert_eq!(first[0]["url"], format!("{BASE}/high/sound01.wav"));
    fake.finish("http.fetch", equibored(&first[0]));
    assert_eq!(fake.waiting("http.fetch")[0]["url"], format!("{BASE}/high/sound02.wav"));
    fake.assert_clean();
}

#[test]
fn lowest_loads_the_low_samples_as_the_originals_option_does() {
    let mut fake = Fake::new("animalese").setting("quality", json!("lowest")).start();
    assert_eq!(fake.waiting("http.fetch")[0]["url"], format!("{BASE}/low/sound01.wav"));
    let mut fake = Fake::new("animalese").setting("quality", json!("med")).start();
    assert_eq!(fake.waiting("http.fetch")[0]["url"], format!("{BASE}/med/sound01.wav"));
    fake.assert_clean();
}

#[test]
fn a_message_is_babbled_with_the_samples() {
    let mut fake = Fake::new("animalese").answer("http.fetch", equibored).setting("volume", json!(50)).start();
    assert_eq!(fake.called_with("http.fetch").len(), 30, "all thirty");
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({}));
    fake.event("message_create", Some("discord:1:3"), Some("7"), false, message("other room"));
    assert!(fake.called_with("audio.play").is_empty());
    fake.event("message_create", Some("discord:1:2"), Some("7"), false, message("ab"));
    assert_eq!(fake.last("audio.play")["volume"], 100, "the gain is in the samples, as the original's gain node");
    let (rate, samples) = played(&fake);
    assert_eq!(rate, 44_100, "pitch 1 plays at the samples' own rate");
    assert_eq!(samples.len(), 8_820, "a tenth of a second a letter");
    assert_eq!(samples[0], 50, "sound01 at half volume");
    assert_eq!(samples[3_969], 100, "sound02 in the next 90 ms slot");
    // Pitch is the playback rate too.
    fake.change(json!({ "pitch": 1.25 }));
    fake.event("message_create", Some("discord:1:2"), Some("7"), false, message("ab"));
    assert_eq!(played(&fake).0, 55_125);
    fake.clear();
    for skipped in ["see https://x.y", "12 :)", ""] {
        fake.event("message_create", Some("discord:1:2"), Some("7"), false, message(skipped));
    }
    assert!(fake.called_with("audio.play").is_empty(), "a link silences the message, as in the original");
    let bot = json!({ "id": "d:2", "room": "discord:1:2", "body": "beep boop", "at": 1, "author": { "id": "8", "name": "bot", "bot": true } });
    fake.event("message_create", Some("discord:1:2"), Some("8"), false, bot);
    assert!(fake.called_with("audio.play").is_empty(), "bots are skipped");
    let long = "a long message ".repeat(4);
    fake.event("message_create", Some("discord:1:2"), Some("7"), false, message(&long));
    assert!(fake.called_with("audio.play").is_empty(), "over the length it is skipped");
    fake.change(json!({ "own": false }));
    fake.event("message_create", Some("discord:1:2"), Some("1"), true, message("mine"));
    assert!(fake.called_with("audio.play").is_empty());
    fake.assert_clean();
}

#[test]
fn the_page_is_the_originals_settings() {
    let mut fake = Fake::new("animalese").answer("http.fetch", equibored).start();
    fake.input(json!({ "kind": "widget", "slot": "settings.page", "id": "#opened", "value": "", "subject": "" }));
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("\"Animalese\"") && page.contains("\"quality\""), "{page}");
    assert!(!page.contains("cut_long") && !page.contains("bots"), "{page}");
    fake.keep_drawings("animalese-page");
    fake.assert_clean();
}
