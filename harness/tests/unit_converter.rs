//! Unit Converter in the helper: the hover bar button, the command and the line under a message.
use ports_harness::{Fake, ok};
use serde_json::json;

fn fake() -> ports_harness::Builder {
    Fake::new("unit-converter").answer("messages.get", |payload| {
        ok(json!({ "id": payload["message"], "room": "discord:1:2", "body": "ran 10 km at 20°C", "body_raw": "ran 10 km at 20°C", "at": 1,
                   "author": { "id": "7", "name": "ada" } }))
    })
}

#[test]
fn the_hover_button_converts_the_whole_message() {
    let mut fake = fake().start();
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({}));
    assert!(fake.slots["message.actions"].to_string().contains("Convert units"), "{}", fake.slots["message.actions"]);
    assert!(fake.decorate("discord:1:2", "d:5", "7", "ran 10 km at 20°C", false).get("tree").is_none());
    fake.click("message.actions", "convert", "d:5");
    assert_eq!(fake.called_with("ui.redecorate").len(), 1);
    let shown = fake.decorate("discord:1:2", "d:5", "7", "ran 10 km at 20°C", false);
    let cells = &shown["tree"]["rows"][0]["cells"];
    let line = cells[0]["text"].as_str().unwrap_or_default().to_owned();
    assert_eq!(line, "ran 6.22mi at 68.00°F - ", "the original's 1.609 and two decimals: {shown}");
    assert_eq!((cells[1]["id"].as_str(), cells[1]["text"].as_str()), (Some("dismiss"), Some("Dismiss")), "{shown}");
    fake.keep_drawings("unit-converter");
    // Dismiss takes the asked-for conversion away again.
    fake.click("message", "dismiss", "d:5");
    let gone = fake.decorate("discord:1:2", "d:5", "7", "ran 10 km at 20°C", false);
    assert!(gone.get("tree").is_none(), "{gone}");
    fake.assert_clean();
}

#[test]
fn metric_as_my_units_converts_the_other_way_and_the_command_converts_text() {
    let mut fake = fake().setting("to", json!("metric")).start();
    let outcome = fake.command("convert", json!({ "text": "5 lb and 100°F" }));
    assert_eq!(outcome["notice"]["text"], "2.27kg and 37.78°C");
    fake.change(json!({ "to": "imperial", "digits": 1, "weight": false }));
    let outcome = fake.command("convert", json!({ "text": "5 km, 20 C, 3 lb, 5 kg" }));
    assert_eq!(outcome["notice"]["text"], "3.1mi, 68.0°F, 3 lb, 5 kg");
}

#[test]
fn every_message_with_units_when_asked_to() {
    let mut fake = fake().setting("auto", json!(true)).start();
    assert_eq!(fake.decorate("discord:1:2", "d:1", "7", "ran 10 km", false)["annotation"]["text"], "ran 6.22mi");
    let none = fake.decorate("discord:1:2", "d:2", "7", "bought 5 lb", false);
    assert!(none.get("annotation").is_none_or(|a| a.is_null()), "imperial stays: {none}");
    fake.assert_clean();
}

#[test]
fn the_old_kinds_line_becomes_switches_once() {
    let mut fake = fake().setting("auto", json!(true)).setting("kinds", json!("length, temperature")).start();
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("\"Kinds to convert\"") && page.contains("\"speed\"") && !page.contains("\"kinds\"") && !page.contains("\"volume\""), "{page}");
    let set: Vec<_> = fake.called_with("settings.set");
    assert!(set.contains(&json!({ "key": "weight", "value": false })) && set.contains(&json!({ "key": "length", "value": true })), "{set:?}");
    assert_eq!(fake.decorate("discord:1:2", "d:1", "7", "ran 10 km", false)["annotation"]["text"], "ran 6.22mi");
    let none = fake.decorate("discord:1:2", "d:2", "7", "bought 5 kg", false);
    assert!(none.get("annotation").is_none_or(|a| a.is_null()), "weights are off now: {none}");
    assert!(page.contains("\"segmented\"") && page.contains("\"Metric\""), "My units is segmented: {page}");
    fake.set_widget("settings.page", "seg.to", "Metric", "");
    assert_eq!(fake.last("settings.set"), json!({ "key": "to", "value": "metric" }));
    fake.keep_drawings("unit-converter-kinds");
    fake.assert_clean();
}
