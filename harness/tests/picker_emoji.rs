//! Picker: Emoji in the helper: the three settings become `ui.picker_options`.
use ports_harness::Fake;
use serde_json::json;

#[test]
fn starts_with_no_settings_and_asks_for_the_defaults() {
    let fake = Fake::new("picker-emoji").start();
    assert_eq!(fake.picker_options, Some(json!({ "hide_unavailable": true, "favourites_first": true, "suggest": "unicode" })));
    assert!(fake.refusals.is_empty(), "{:?}", fake.refusals);
    fake.assert_clean();
}

#[test]
fn shown_emojis_picks_the_suggest_field() {
    let mut fake = Fake::new("picker-emoji").start();
    fake.change(json!({ "shown_emojis": "onlyUnicode" }));
    assert_eq!(fake.picker_options, Some(json!({ "hide_unavailable": true, "favourites_first": true, "suggest": "unicode" })));
    fake.change(json!({ "shown_emojis": "currentServer" }));
    assert_eq!(fake.picker_options, Some(json!({ "hide_unavailable": true, "favourites_first": true, "suggest": "here" })));
    fake.change(json!({ "shown_emojis": "all" }));
    assert_eq!(fake.picker_options, Some(json!({ "hide_unavailable": true, "favourites_first": true })));
    fake.assert_clean();
}

#[test]
fn each_switch_changes_its_own_field() {
    let mut fake = Fake::new("picker-emoji").start();
    fake.change(json!({ "hide_unavailable": false }));
    assert_eq!(fake.picker_options, Some(json!({ "favourites_first": true, "suggest": "unicode" })));
    fake.change(json!({ "favourites_first": false, "shown_emojis": "all" }));
    assert_eq!(fake.picker_options, None);
    fake.change(json!({ "hide_unavailable": true }));
    assert_eq!(fake.picker_options, Some(json!({ "hide_unavailable": true })));
    assert!(fake.refusals.is_empty());
    fake.assert_clean();
}

#[test]
fn yapfasts_own_ways_take_everything_back() {
    let fake = Fake::new("picker-emoji")
        .setting("hide_unavailable", json!(false))
        .setting("favourites_first", json!(false))
        .setting("shown_emojis", json!("all"))
        .start();
    assert_eq!(fake.picker_options, None);
    fake.assert_clean();
}

#[test]
fn draws_nothing() {
    let fake = Fake::new("picker-emoji").start();
    assert!(fake.slots.is_empty());
    assert!(fake.suggestions.is_empty());
    fake.assert_clean();
}
