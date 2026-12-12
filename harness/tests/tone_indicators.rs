//! Tone Indicators in the helper: each indicator's meaning on hover, and a
//! line under the message as an option.
use ports_harness::Fake;
use serde_json::json;

#[test]
fn each_tone_gets_its_meaning_on_hover() {
    let mut fake = Fake::new("tone-indicators").start();
    let marked = fake.decorate("discord:1:2", "d:1", "9", "that is fine /srs thanks /s", false);
    assert_eq!(marked["marks"], json!([
        { "text": "/srs", "style": "italic", "tooltip": "Serious" },
        { "text": "/s", "style": "italic", "tooltip": "Sarcastic" },
    ]), "{marked}");
    assert!(marked.get("annotation").is_none(), "{marked}");
    fake.change(json!({ "line": true }));
    let line = fake.decorate("discord:1:2", "d:1", "9", "that is fine /srs thanks /gen", false);
    assert_eq!(line["annotation"]["text"], "/srs = serious · /gen = genuine", "{line}");
    fake.change(json!({ "line": false, "look": "none" }));
    let bare = fake.decorate("discord:1:2", "d:1", "9", "that is fine /srs", false);
    assert!(bare.get("marks").is_none() && bare["annotation"]["text"] == "/srs = serious", "{bare}");
    let none = fake.decorate("discord:1:2", "d:2", "9", "a/b/c", false);
    assert!(none.get("annotation").is_none());
    fake.assert_clean();
}

#[test]
fn own_indicators_and_prefix_and_own_messages() {
    let mut fake = Fake::new("tone-indicators")
        .setting("prefix", json!("\\"))
        .setting("mine", json!(false))
        .setting("custom", json!([{ "short": "zz", "meaning": "sleepy" }]))
        .start();
    assert_eq!(fake.decorate("discord:1:2", "d:1", "9", "ok \\ZZ", false)["marks"][0], json!({ "text": "\\ZZ", "style": "italic", "tooltip": "Sleepy" }));
    assert!(fake.decorate("discord:1:2", "d:2", "9", "ok \\zz", true).is_null());
}

#[test]
fn drawn_for_the_screenshots() {
    let mut fake = Fake::new("tone-indicators").start();
    let line = fake.decorate("discord:1:2", "d:1", "9", "i am leaving the project /j /hj but also /srs we need to talk /gen /nm", false);
    assert_eq!(line["marks"].as_array().map(Vec::len), Some(5), "{line}");
    fake.assert_clean();
    fake.keep_drawings("tone-indicators");
}
