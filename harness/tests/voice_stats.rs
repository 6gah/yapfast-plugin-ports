//! Voice Stats in the helper: time with each person adds up across the
//! changes of a call and a timer's tick, and shows on their profile.
use ports_harness::{Fake, words};
use serde_json::json;

fn call(at: u64, people: serde_json::Value) -> Vec<serde_json::Value> {
    vec![json!({ "kind": "voice_state", "network": "discord", "at": at, "room": null, "author": null, "own": true,
        "payload": { "room": "discord:1:9", "name": "Lounge", "phase": "connected", "people": people } })]
}

const T0: u64 = 1_767_225_600_000;

#[test]
fn time_with_each_person_adds_up() {
    let mut fake = Fake::new("voice-stats").start();
    fake.events(call(T0, json!([{ "id": "1", "name": "me", "own": true }, { "id": "2", "name": "Ada" }])));
    fake.events(call(T0 + 30 * 60_000, json!([{ "id": "1", "name": "me", "own": true }, { "id": "2", "name": "Ada" }, { "id": "3", "name": "Bo" }])));
    fake.events(call(T0 + 60 * 60_000, json!([{ "id": "1", "name": "me", "own": true }, { "id": "3", "name": "Bo" }])));
    let totals = &fake.storage["totals"];
    assert_eq!(totals["2"]["ms"], 60 * 60_000, "Ada was with you for the whole hour");
    assert_eq!(totals["3"]["ms"], 30 * 60_000);
    assert_eq!(totals["2"]["calls"], 1);
    fake.events(vec![json!({ "kind": "voice_state", "network": "discord", "at": T0 + 61 * 60_000, "room": null, "author": null, "own": true, "payload": { "room": null, "people": [] } })]);
    // Their profile opens: the time together is a line on it, for them alone.
    fake.profile_open("2", Some("1"));
    let line = words(fake.person_slot("profile.section", "2").expect("a line for Ada"));
    assert!(line.contains("1h 0m 0s"), "{line}");
    fake.profile_open("77", Some("1"));
    assert!(fake.person_slot("profile.section", "77").is_none(), "nobody to say anything of");
    assert!(fake.slots.get("profile.section").is_none());
    fake.menu("together", "3");
    assert!(words(&fake.slots["dialog"]).contains("30m") || words(&fake.slots["dialog"]).contains("31m"));
    let said = fake.command("voicestats", json!({}));
    assert!(said["notice"]["text"].as_str().unwrap().find("Ada").unwrap() < said["notice"]["text"].as_str().unwrap().find("Bo").unwrap());
    fake.keep_drawings("voice-stats");
    fake.assert_clean();
}
