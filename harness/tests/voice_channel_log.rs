//! Voice Channel Log in the helper: calls are logged and shown with /vclog.
use ports_harness::{Fake, words};
use serde_json::json;

fn state(people: serde_json::Value) -> serde_json::Value {
    json!({ "room": "discord:1:9", "name": "Lounge", "phase": "connected", "people": people })
}

fn emit(fake: &mut Fake, people: serde_json::Value) {
    fake.event("voice_state", Some("discord:1:9"), None, false, state(people));
}

#[test]
fn joins_mutes_and_leaves_are_logged_and_shown() {
    let mut fake = Fake::new("voice-channel-log").running_clock().start();
    emit(&mut fake, json!([{ "id": "1", "name": "Ada", "own": true }]));
    emit(&mut fake, json!([{ "id": "1", "name": "Ada", "own": true }, { "id": "2", "name": "Bob" }]));
    emit(&mut fake, json!([{ "id": "1", "name": "Ada", "own": true }, { "id": "2", "name": "Bob", "muted": true, "video": true }]));
    emit(&mut fake, json!([{ "id": "1", "name": "Ada", "own": true }]));
    let lines: Vec<String> = fake.storage["logs"]["discord:1:9"][1]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| format!("{} {}", e[1].as_str().unwrap(), e[2].as_str().unwrap()))
        .collect();
    assert_eq!(lines, vec!["You Joined the channel", "Bob Joined the channel", "Bob Muted", "Bob Turned on camera", "Bob Left the channel"]);
    fake.command("vclog", json!({}));
    let shown = fake.slots["dialog"].to_string();
    assert!(shown.contains("Lounge logs") && shown.contains("Turned on camera") && shown.contains("Clear logs"), "{shown}");
    let shown = words(&fake.slots["dialog"]);
    // Discord's compact times ("3:56 AM") with how far into the call each is.
    let times: Vec<&str> = shown.lines().filter(|l| (l.ends_with(" AM") || l.ends_with(" PM")) && l.contains(':')).collect();
    assert!(times.len() >= 5, "{times:?}\n{shown}");
    assert!(shown.contains("start of call"), "{shown}");
    fake.assert_clean();
}

#[test]
fn settings_filter_and_clear_forgets() {
    let mut fake = Fake::new("voice-channel-log").setting("mutes", json!(false)).setting("self", json!(false)).start();
    emit(&mut fake, json!([{ "id": "1", "name": "Ada", "own": true }, { "id": "2", "name": "Bob" }]));
    emit(&mut fake, json!([{ "id": "1", "name": "Ada", "own": true, "muted": true }, { "id": "2", "name": "Bob", "muted": true }]));
    let entries = fake.storage["logs"]["discord:1:9"][1].as_array().unwrap().clone();
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert_eq!((entries[0][1].as_str(), entries[0][2].as_str()), (Some("Bob"), Some("Was already in the channel")));
    assert_eq!(fake.command("vclog-clear", json!({}))["notice"]["text"], "Voice logs cleared");
    assert_eq!(fake.storage["logs"], json!({}));
}

#[test]
fn drawn_for_the_screenshots() {
    let mut fake = Fake::new("voice-channel-log").running_clock().start();
    let me = json!({ "id": "1", "name": "Ada", "own": true });
    let bob = |extra: serde_json::Value| {
        let mut p = json!({ "id": "2", "name": "Bob" });
        p.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        p
    };
    let clara = |extra: serde_json::Value| {
        let mut p = json!({ "id": "3", "name": "Clara" });
        p.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        p
    };
    let none = json!({});
    // Minutes apart, so each entry has its own time and its own distance into the call.
    emit(&mut fake, json!([me]));
    fake.clock_ms += 60_000;
    emit(&mut fake, json!([me, bob(none.clone())]));
    fake.clock_ms += 3 * 60_000;
    emit(&mut fake, json!([me, bob(none.clone()), clara(none.clone())]));
    fake.clock_ms += 60_000;
    emit(&mut fake, json!([me, bob(json!({ "muted": true })), clara(none.clone())]));
    fake.clock_ms += 4 * 60_000;
    emit(&mut fake, json!([me, bob(json!({ "muted": true })), clara(json!({ "streaming": true }))]));
    fake.clock_ms += 53 * 60_000;
    emit(&mut fake, json!([me, clara(json!({ "streaming": true }))]));
    assert!(fake.slots["call.actions"].to_string().contains("\"file\""), "the button over the call");
    fake.click("call.actions", "logs", "discord:1:9");
    assert!(fake.slots.contains_key("dialog"));
    let shown = words(&fake.slots["dialog"]);
    for want in ["start of call", "1m into the call", "4m into the call", "9m into the call", "1h 2m into the call"] {
        assert!(shown.contains(want), "{want}: {shown}");
    }
    let tree = fake.slots["dialog"].to_string();
    for icon in ["chevron-right", "mic-off", "eye", "chevron-left"] {
        assert!(tree.contains(icon), "{icon}: {tree}");
    }
    fake.keep_drawings("voice-channel-log");
    fake.click("dialog", "clear", "");
    assert_eq!(fake.storage["logs"]["discord:1:9"][1], json!([]), "Clear logs forgets this channel's log");
    assert!(fake.slots["dialog"].to_string().contains("No logs to display."));
    fake.assert_clean();
}

#[test]
fn blocked_people_can_be_left_out_and_the_page_is_grouped() {
    let mut fake = Fake::new("voice-channel-log")
        .setting("ignore_blocked", json!(true))
        .answer("people.blocked", |_| ports_harness::ok(json!([{ "id": "3", "name": "Troll" }])))
        .start();
    emit(&mut fake, json!([{ "id": "1", "name": "Ada", "own": true }]));
    emit(&mut fake, json!([{ "id": "1", "name": "Ada", "own": true }, { "id": "2", "name": "Bob" }, { "id": "3", "name": "Troll" }]));
    emit(&mut fake, json!([{ "id": "1", "name": "Ada", "own": true }, { "id": "2", "name": "Bob" }, { "id": "3", "name": "Troll", "muted": true }]));
    let who: Vec<String> = fake.storage["logs"]["discord:1:9"][1].as_array().unwrap().iter().map(|e| e[1].as_str().unwrap().to_owned()).collect();
    assert_eq!(who, vec!["You", "Bob"], "the blocked person isn't logged");
    fake.input(json!({ "kind": "widget", "slot": "settings.page", "id": "#opened", "value": "", "subject": "" }));
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("Logging") && page.contains("ignore_blocked") && page.contains("Added in this port") && page.contains("system_time"), "{page}");
    fake.keep_drawings("voice-channel-log-page");
    fake.assert_clean();
}
