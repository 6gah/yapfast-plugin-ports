//! Message Colors in the helper: colour codes drawn in their own colour.
use ports_harness::Fake;
use serde_json::json;

#[test]
fn colour_codes_are_coloured_in_the_text() {
    let mut fake = Fake::new("message-colors").start();
    let answer = fake.decorate("discord:1:2", "d:1", "9", "try #FF0042 or rgb(0, 128, 255)", false);
    let marks = answer["marks"].as_array().expect("marks");
    assert_eq!(marks.len(), 2, "{answer}");
    assert_eq!(marks[0], json!({ "text": "#FF0042", "style": "colour", "colour": "#ff0042" }));
    assert_eq!(marks[1], json!({ "text": "rgb(0, 128, 255)", "style": "colour", "colour": "#0080ff" }));
    assert!(answer.get("tree").is_none(), "no card under it: {answer}");
    assert!(fake.decorate("discord:1:2", "d:2", "9", "nothing here, issue #123", false).get("marks").is_none());
    fake.assert_clean();
}

#[test]
fn render_types() {
    let mut fake = Fake::new("message-colors").setting("render", json!("background")).start();
    let answer = fake.decorate("discord:1:2", "d:1", "9", "#fc0 and #FF0042", false);
    assert_eq!(answer["marks"][0], json!({ "text": "#fc0", "style": "colour", "colour": "#1e1f22", "background": "#ffcc00" }));
    assert_eq!(answer["marks"][1]["colour"], "#ffffff", "{answer}");
    fake.change(json!({ "render": "block" }));
    let card = fake.decorate("discord:1:2", "d:2", "9", "#fc0 and #FF0042", false);
    let cells = card["tree"]["rows"][0]["cells"].as_array().expect("cells");
    assert_eq!(cells[0], json!({ "kind": "swatch", "colour": "#ffcc00", "text": "#fc0" }));
    assert!(card.get("marks").is_none(), "{card}");
    fake.assert_clean();
}

#[test]
fn settings_narrow_what_counts() {
    let mut fake = Fake::new("message-colors")
        .setting("forms", json!("long"))
        .setting("mine", json!(false))
        .start();
    assert!(fake.decorate("discord:1:2", "d:1", "9", "#abc rgb(1,2,3)", false).get("marks").is_none());
    assert!(fake.decorate("discord:1:2", "d:2", "9", "#aabbcc", true).get("marks").is_none());
    assert!(fake.decorate("discord:1:2", "d:3", "9", "#aabbcc", false).get("marks").is_some());
}

#[test]
fn short_hex_codes_can_be_left_out() {
    let mut fake = Fake::new("message-colors").start();
    assert!(fake.decorate("discord:1:2", "d:1", "9", "#39f", false).get("marks").is_some(), "on by default");
    fake.change(json!({ "short_hex": false }));
    assert!(fake.decorate("discord:1:2", "d:2", "9", "#39f", false).get("marks").is_none());
    assert!(fake.decorate("discord:1:2", "d:3", "9", "#3399ff", false).get("marks").is_some());
    fake.assert_clean();
}

#[test]
fn drawn_for_the_screenshots() {
    let mut fake = Fake::new("message-colors").start();
    let answer = fake.decorate("discord:1:2", "d:1", "9", "palette: #FF0042, #39f, rgb(0, 128, 255), hsl(140, 60%, 45%) and #1e1e2eaa", false);
    assert_eq!(answer["marks"].as_array().unwrap().len(), 5, "{answer}");
    // The other two render types, each on a row of its own.
    fake.change(json!({ "render": "background" }));
    fake.decorate("discord:1:2", "d:2", "9", "background: #FF0042, rgb(0, 128, 255), hsl(140, 60%, 45%), #fc0", false);
    fake.change(json!({ "render": "block" }));
    fake.decorate("discord:1:2", "d:3", "9", "block: #FF0042, rgb(0, 128, 255), hsl(140, 60%, 45%), #fc0", false);
    fake.assert_clean();
    fake.keep_drawings("message-colors");
}
