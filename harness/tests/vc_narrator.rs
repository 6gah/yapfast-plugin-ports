//! VC Narrator in the helper: the call's changes are spoken, with names asked
//! for and the lines' words from the settings.
use ports_harness::{Fake, ok};
use serde_json::json;

fn call(people: serde_json::Value) -> serde_json::Value {
    json!({ "room": "discord:1:9", "name": "Lounge", "phase": "connected", "people": people })
}

#[test]
fn joins_leaves_and_mutes_are_spoken() {
    let mut fake = Fake::new("vc-narrator")
        .setting("mute", json!("{{USER}} went quiet"))
        .setting("leave", json!("{{USER}} left {{CHANNEL}}"))
        .answer("people.get", |payload| match payload["person"].as_str() {
            Some("2") => ok(json!({ "id": "2", "name": "bo", "display_name": "Bo" })),
            _ => json!({ "error": { "message": "not in the open room" } }),
        })
        .start();
    fake.event("voice_state", None, None, true, call(json!([{ "id": "1", "own": true }])));
    assert_eq!(fake.last("audio.speak")["text"], "You joined Lounge");
    fake.event("voice_state", None, None, false, call(json!([{ "id": "1", "own": true }, { "id": "2" }, { "id": "3" }])));
    let said: Vec<String> = fake.called_with("audio.speak").iter().map(|c| c["text"].as_str().unwrap().to_owned()).collect();
    assert!(said.contains(&"Bo joined".to_owned()) && said.contains(&"Someone joined".to_owned()), "{said:?}");
    fake.event("voice_state", None, None, false, call(json!([{ "id": "1", "own": true, "muted": true }, { "id": "2", "muted": true }])));
    let said: Vec<String> = fake.called_with("audio.speak").iter().map(|c| c["text"].as_str().unwrap().to_owned()).collect();
    assert!(said.contains(&" went quiet".to_owned()), "your own mute is said, with no name, as the original does: {said:?}");
    assert!(!said.iter().any(|line| line.contains("Bo went quiet")), "others' mutes are not said: {said:?}");
    assert!(said.contains(&"Someone left Lounge".to_owned()), "the original's {{{{USER}}}} form works too: {said:?}");
    fake.assert_clean();
}

#[test]
fn names_come_with_the_call_and_the_voice_is_the_settings() {
    let mut fake = Fake::new("vc-narrator").setting("voice", json!("en-gb")).setting("rate", json!(130)).start();
    fake.event("voice_state", None, None, true, call(json!([{ "id": "1", "name": "me", "own": true }])));
    fake.event("voice_state", None, None, false, call(json!([{ "id": "1", "name": "me", "own": true }, { "id": "8", "name": "Ivy" }])));
    let said = fake.last("audio.speak");
    assert_eq!(said, json!({ "text": "Ivy joined", "voice": "en-gb", "rate": 130, "volume": 100 }));
    assert!(fake.called_with("people.get").is_empty());
}

#[test]
fn the_page_plays_example_sounds() {
    let mut fake = Fake::new("vc-narrator").setting("leave", json!("{user} left {channel}")).start();
    fake.click("settings.page", "#opened", "");
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("Play example sounds") && page.contains("sample.undeafen") && page.contains("settings_form"), "{page}");
    fake.click("settings.page", "sample.leave", "");
    assert_eq!(fake.last("audio.speak")["text"], "you left general");
    fake.keep_drawings("vc-narrator");
    fake.assert_clean();
}

#[test]
fn moving_says_the_move_line_and_your_name_only_when_asked() {
    let mut fake = Fake::new("vc-narrator").setting("say_own_name", json!(true)).start();
    fake.event("voice_state", None, None, true, call(json!([{ "id": "1", "name": "Ada", "own": true }])));
    let elsewhere = json!({ "room": "discord:1:10", "name": "Games", "phase": "connected", "people": [{ "id": "1", "name": "Ada", "own": true }] });
    fake.event("voice_state", None, None, true, elsewhere);
    assert_eq!(fake.last("audio.speak")["text"], "Ada moved to Games");
    fake.change(json!({ "say_own_name": false, "move": "moved to {channel}{user}" }));
    fake.event("voice_state", None, None, true, call(json!([{ "id": "1", "name": "Ada", "own": true }])));
    assert_eq!(fake.last("audio.speak")["text"], "moved to Lounge", "no name without Say Own Name");
    fake.click("settings.page", "#opened", "");
    let page = fake.slots["settings.page"].to_string();
    for part in ["sample.move", "\"Voice\"", "\"Messages\"", "Added in this port", "say_own_name"] {
        assert!(page.contains(part), "{part}: {page}");
    }
    fake.keep_drawings("vc-narrator-page");
    fake.assert_clean();
}
