//! Wiggly Text in the helper: the words between each pair get a moving mark,
//! each syntax in its style, and /wiggle writes the syntax into the composer.
use ports_harness::Fake;
use serde_json::json;

fn quiet(answer: &serde_json::Value) -> bool {
    answer.is_null() || answer.as_object().is_some_and(|o| o.keys().all(|key| key == "body"))
}

#[test]
fn words_between_the_delimiters_wiggle() {
    let mut fake = Fake::new("wiggly-text").setting("circle_style", json!("rainbow")).start();
    let shown = fake.decorate("discord:1:2", "d:1", "7", "so <~wiggly~> and )~gay~(", false);
    assert_eq!(shown["marks"], json!([{ "text": "wiggly", "style": "wiggle" }, { "text": "gay", "style": "rainbow" }]));
    assert_eq!(shown["replace"], json!([{ "from": "<~wiggly~>", "to": "wiggly" }, { "from": ")~gay~(", "to": "gay" }]), "the delimiters come off the screen");
    assert!(quiet(&fake.decorate("discord:1:2", "d:2", "7", "plain words", false)));
    let again = fake.decorate("discord:1:2", "d:6", "7", "wiggly <~wiggly~>", false);
    assert_eq!(again["marks"], json!([{ "text": "<~wiggly~>", "style": "wiggle" }]));
    assert!(again.get("replace").is_none(), "words said twice keep their pair");
    let coded = fake.decorate("discord:1:2", "d:8", "7", "<~hi~> and `<~hi~>`", false);
    assert!(coded.get("replace").is_none(), "a pair also in code keeps its delimiters");
    let mixed = fake.decorate("discord:1:2", "d:9", "7", "<~yo~> and ```\n<~hi~>\n```", false);
    assert_eq!(mixed["replace"], json!([{ "from": "<~yo~>", "to": "yo" }]));
    fake.change(json!({ "hide_delimiters": false }));
    let kept = fake.decorate("discord:1:2", "d:7", "7", "so <~wiggly~>", false);
    assert_eq!(kept["marks"], json!([{ "text": "wiggly", "style": "wiggle" }]));
    assert!(kept.get("replace").is_none(), "delimiters kept when asked");
    fake.change(json!({ "hide_delimiters": true }));

    fake.change(json!({ "custom_open": "{~", "custom_close": "~}" }));
    let custom = fake.decorate("discord:1:2", "d:3", "7", "{~mine~}", false);
    assert_eq!(custom["marks"], json!([{ "text": "mine", "style": "rainbow" }]));
    fake.change(json!({ "x_style": "off", "own": false }));
    assert!(quiet(&fake.decorate("discord:1:2", "d:4", "7", "<~still~>", false)), "a syntax turned off");
    assert!(quiet(&fake.decorate("discord:1:2", "d:5", "me", "^~mine~^", true)), "your own left alone");
    assert!(!fake.called_with("ui.redecorate").is_empty());

    fake.command("wiggle", json!({ "text": "hello", "way": "up-down" }));
    assert_eq!(fake.last("composer.insert"), json!({ "room": "discord:1:2", "text": "^~hello~^" }));
    fake.keep_drawings("wiggly-text");
    fake.assert_clean();
}

#[test]
fn the_page_says_the_syntaxes_in_groups() {
    let mut fake = Fake::new("wiggly-text").start();
    fake.input(json!({ "kind": "widget", "slot": "settings.page", "id": "#opened", "value": "", "subject": "" }));
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("You can make text wiggle with the following syntaxes.") && page.contains("Syntaxes") && page.contains("Your own pair") && page.contains("custom_style") && page.contains("hide_delimiters"), "{page}");
    fake.keep_drawings("wiggly-text-page");
    fake.assert_clean();
}
