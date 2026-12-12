//! Picker: GIFs and Stickers in the helper: the three settings become `ui.picker_options`.
use ports_harness::Fake;
use serde_json::json;

#[test]
fn starts_with_no_settings_and_asks_for_all_three() {
    let fake = Fake::new("picker-gif-sticker").start();
    assert_eq!(
        fake.picker_options,
        Some(json!({ "gif_pick": "insert", "sticker_pick": "insert", "gif_tab": "favourites" }))
    );
    assert!(fake.refusals.is_empty(), "{:?}", fake.refusals);
    fake.assert_clean();
}

#[test]
fn each_setting_changes_its_own_field() {
    let mut fake = Fake::new("picker-gif-sticker").start();
    fake.change(json!({ "gif_pick": "send" }));
    assert_eq!(fake.picker_options, Some(json!({ "sticker_pick": "insert", "gif_tab": "favourites" })));
    fake.change(json!({ "sticker_pick": "send" }));
    assert_eq!(fake.picker_options, Some(json!({ "gif_tab": "favourites" })));
    fake.change(json!({ "gif_pick": "insert", "gif_tab": "trending" }));
    assert_eq!(fake.picker_options, Some(json!({ "gif_pick": "insert" })));
    fake.assert_clean();
}

#[test]
fn yapfasts_own_ways_take_everything_back() {
    let mut fake = Fake::new("picker-gif-sticker")
        .setting("gif_pick", json!("send"))
        .setting("sticker_pick", json!("send"))
        .setting("gif_tab", json!("trending"))
        .start();
    assert_eq!(fake.picker_options, None);
    fake.change(json!({ "gif_tab": "favourites" }));
    assert_eq!(fake.picker_options, Some(json!({ "gif_tab": "favourites" })));
    fake.change(json!({ "gif_tab": "trending" }));
    assert_eq!(fake.picker_options, None);
    assert!(fake.refusals.is_empty());
    fake.assert_clean();
}

#[test]
fn draws_nothing_and_asks_for_no_more_than_ui_modify() {
    let fake = Fake::new("picker-gif-sticker").start();
    assert!(fake.slots.is_empty());
    assert!(fake.suggestions.is_empty());
    fake.assert_clean();
}
