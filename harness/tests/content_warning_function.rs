//! Content Warning against the rendered body the real host decorates with:
//! the marks name text that is really in the row, and the settings switch what is covered.
use ports_harness::{Fake, real::{self, Part::*}};
use serde_json::json;

fn room() -> String {
    real::room(real::GUILD, real::CHANNEL)
}

fn marks(answer: &serde_json::Value) -> Vec<String> {
    answer["marks"].as_array().map(|m| m.iter().map(|m| m["text"].as_str().unwrap().to_owned()).collect()).unwrap_or_default()
}

/// The decorate request's `body` is the TIMELINE body: `@Bob`, `:wave:`, date text.
fn body() -> String {
    real::shown_text(&[
        Text("look at this gore "),
        User { id: real::BOB, name: "Bob" },
        Text(" "),
        Emoji { name: "wave", id: real::EMOJI, animated: false },
        Text(" https://example.com/x "),
        Time { unix: 1_767_225_600, style: "R", shown: "1 Jan 2026" },
    ])
}

#[test]
fn words_in_the_rendered_body_are_covered_and_no_id_shape_is_marked() {
    let mut fake = Fake::new("content-warning").setting("words", json!([{ "word": "gore" }, { "word": "wave" }])).start();
    let body = body();
    let answer = fake.decorate(&room(), &real::message_id(real::MESSAGE), "Alice", &body, false);
    let covered = marks(&answer);
    assert!(!covered.is_empty(), "{answer}");
    for text in &covered {
        assert!(body.contains(text.as_str()), "a mark names text that is in the row: {text}");
        assert!(!text.contains("discord:") && !text.contains("d:") && !text.contains("<@"), "{text}");
    }
    assert!(covered.contains(&"gore".to_owned()));
    // A trigger word that is only inside a raw token isn't in the rendered body: not covered.
    let mut fake = Fake::new("content-warning").setting("words", json!([{ "word": "1206166457415639042" }])).start();
    assert!(marks(&fake.decorate(&room(), "d:1", "Alice", &body, false)).is_empty(), "ids are not in the rendered body");
}

#[test]
fn the_settings_change_what_is_covered() {
    let mut fake = Fake::new("content-warning").setting("words", json!([{ "word": "gore" }])).start();
    let body = body();
    // Notice says what, the whole message mode covers plain runs, links and mentions stay.
    fake.change(json!({ "notice": "words", "cover": "message", "blur_media": false }));
    let answer = fake.decorate(&room(), "d:1", "Alice", &body, false);
    assert_eq!(answer["annotation"]["text"], "Covered: gore");
    assert!(answer.get("blur_media").is_none_or(|b| b == false));
    assert!(marks(&answer).iter().all(|text| !text.contains("https://")), "{answer}");
    // Case sensitive + whole word make "Gore" not match "gore"; regex mode takes a pattern.
    fake.change(json!({ "cover": "words", "case": true, "whole_word": true }));
    assert!(marks(&fake.decorate(&room(), "d:2", "Alice", "GORE", false)).is_empty());
    fake.change(json!({ "case": false, "regex": true, "words": [{ "word": "go+re" }] }));
    assert_eq!(marks(&fake.decorate(&room(), "d:3", "Alice", "a gooore b", false)), vec!["gooore"]);
    // Own messages: only when asked.
    fake.change(json!({ "own": false }));
    assert!(marks(&fake.decorate(&room(), "d:4", "Me", "gore", true)).is_empty());
    fake.change(json!({ "own": true }));
    assert!(!marks(&fake.decorate(&room(), "d:5", "Me", "gore", true)).is_empty());
    fake.assert_clean();
}
