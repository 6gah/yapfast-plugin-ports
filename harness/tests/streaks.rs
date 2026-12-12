//! Streaks in the helper: days both wrote make a badge after their name.
use ports_harness::{Fake, ok};
use serde_json::json;

const DAY: u64 = 86_400_000;
/// The harness's clock: 2026-01-01 00:00 UTC.
const TODAY: u64 = 1_767_225_600_000;
const ROOM: &str = "discord:@me:77";

fn message(days_ago: u64, own: bool) -> serde_json::Value {
    json!({ "id": format!("d:{days_ago}{own}"), "room": ROOM, "body": "hi", "at": TODAY - days_ago * DAY + 3_600_000,
        "author": { "id": if own { "1" } else { "2" }, "name": "x", "own": own } })
}

fn history() -> serde_json::Value {
    let mut all = Vec::new();
    for ago in [3, 2, 1] {
        all.push(message(ago, true));
        all.push(message(ago, false));
    }
    json!(all)
}

#[test]
fn history_makes_a_streak_and_it_shows_on_their_messages() {
    let mut fake = Fake::new("streaks").setting("outside_dms", json!(false)).answer("messages.history", |_| ok(history())).start();
    fake.event("room_selected", Some(ROOM), None, true, json!({ "id": ROOM, "name": "Ada", "dm": true }));
    let line = fake.decorate(ROOM, "d:1false", "2", "hello", false);
    assert_eq!(line["author"], json!([{ "text": "🔥 3", "tone": "muted", "tooltip": "3 day streak" }]), "grey until today is done: {line}");
    assert!(fake.decorate(ROOM, "d:2false", "2", "older", false).get("author").is_some(), "on every one of their messages");
    assert!(fake.decorate(ROOM, "d:1true", "1", "mine", true).get("author").is_none());
    assert!(fake.decorate("discord:1:2", "d:7", "2", "server", false).get("author").is_none());
    fake.change(json!({ "every": false }));
    assert!(fake.decorate(ROOM, "d:2false", "2", "older", false).get("author").is_none(), "only their latest");
    assert_eq!(fake.command_in("streak", json!({}), ROOM)["notice"]["text"], "🔥 3 days in a row; write to each other today to keep it going");
    fake.assert_clean();
}

#[test]
fn new_messages_today_complete_the_day() {
    let mut fake = Fake::new("streaks").answer("messages.history", |_| ok(history())).start();
    fake.event("room_selected", Some(ROOM), None, true, json!({ "id": ROOM, "name": "Ada", "dm": true }));
    for own in [true, false] {
        fake.event("message_create", Some(ROOM), None, own, message(0, own));
    }
    assert_eq!(fake.command_in("streak", json!({}), ROOM)["notice"]["text"], "🔥 4 days in a row, and today is done");
    let mut quiet = Fake::new("streaks").setting("min", json!(5)).start();
    quiet.event("message_create", Some(ROOM), None, false, message(0, false));
    assert!(quiet.decorate(ROOM, "d:0false", "2", "x", false).get("author").is_none());
    assert_eq!(fake.decorate(ROOM, "d:0false", "2", "x", false)["author"][0]["tone"], "warning", "both wrote today: its colour");
    assert_eq!(quiet.command_in("streak", json!({}), ROOM)["notice"]["text"], "No streak here yet");
}

#[test]
fn their_messages_in_servers_carry_the_dm_streak_when_asked() {
    const ADA: &str = "559426966151757824";
    let history = json!((1..=3u64).rev().flat_map(|ago| [true, false].map(|own| json!({
        "id": format!("d:{ago}{own}"), "room": ROOM, "body": "hi", "at": TODAY - ago * DAY + 3_600_000,
        "author": { "id": if own { "1" } else { ADA }, "name": if own { "me" } else { "Ada Lovelace-Byron of a very long name" }, "own": own } }))).collect::<Vec<_>>());
    let mut fake = Fake::new("streaks").answer("messages.history", move |_| ok(history.clone())).start();
    fake.event("room_selected", Some(ROOM), None, true, json!({ "id": ROOM, "name": "Ada", "dm": true }));
    let there = fake.decorate("discord:1:2", "d:900", ADA, "hello server", false);
    assert_eq!(there["author"][0]["text"], "🔥 3", "on by default, as the original: {there}");
    assert!(fake.decorate("discord:1:2", "d:901", "659426966151757824", "someone else", false).get("author").is_none());
    let home = fake.decorate(ROOM, "d:1false", ADA, "hello", false);
    assert_eq!(home["author"][0]["tooltip"], "3 day streak", "{home}");
    let captions = sections_cover_every_setting(&fake.slots["settings.page"], "streaks");
    assert_eq!(captions, ["Where it shows", "Colours", "Counting"]);
    fake.input(json!({ "kind": "widget", "slot": "settings.page", "id": "#opened", "value": "", "subject": "" }));
    assert!(ports_harness::words(&fake.slots["settings.page"]).contains("Elite #9b39fe"));
    fake.assert_clean();
    fake.keep_drawings("streaks");

    let mut off = Fake::new("streaks").answer("messages.history", |_| ok(history_with(ADA))).setting("outside_dms", json!(false)).start();
    off.event("room_selected", Some(ROOM), None, true, json!({ "id": ROOM, "name": "Ada", "dm": true }));
    assert!(off.decorate("discord:1:2", "d:900", ADA, "hello server", false).get("author").is_none(), "off when asked");
}

fn history_with(person: &str) -> serde_json::Value {
    let mut all = history();
    for message in all.as_array_mut().unwrap() {
        if message["author"]["own"] == false {
            message["author"]["id"] = json!(person);
        }
    }
    all
}

/// Every manifest setting is drawn once, in a section's form under a caption,
/// and the page has no catch-all form.
fn sections_cover_every_setting(page: &serde_json::Value, port: &str) -> Vec<String> {
    let manifest: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(ports_harness::folder(port).join("yapfast-plugin.json")).unwrap()).unwrap();
    let mut keys: Vec<String> = manifest["settings"].as_array().unwrap().iter().map(|s| s["key"].as_str().unwrap().to_owned()).collect();
    let mut drawn = Vec::new();
    let mut captions = Vec::new();
    for row in page["rows"].as_array().unwrap() {
        for cell in row["cells"].as_array().unwrap() {
            match cell["kind"].as_str() {
                Some("caption") => captions.push(cell["text"].as_str().unwrap().to_owned()),
                Some("settings_form") => {
                    let options = cell["options"].as_array().unwrap();
                    assert!(!options.is_empty(), "a form of every setting: {cell}");
                    drawn.extend(options.iter().map(|key| key.as_str().unwrap().to_owned()));
                }
                _ => {}
            }
        }
    }
    let mut sorted = drawn.clone();
    sorted.sort();
    keys.sort();
    assert_eq!(sorted, keys, "each setting drawn once");
    captions
}
