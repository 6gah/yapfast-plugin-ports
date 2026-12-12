//! Image Zoom in the helper: the four settings become `ui.media_options`.
use ports_harness::Fake;
use serde_json::json;

#[test]
fn starts_with_no_settings_and_asks_for_the_wheel_zoom() {
    let fake = Fake::new("image-zoom").start();
    assert_eq!(
        fake.media_options,
        Some(json!({ "viewer_zoom": true, "invert_scroll": false, "zoom_speed": 0.5, "max_zoom": 10.0 }))
    );
    assert!(fake.refusals.is_empty(), "{:?}", fake.refusals);
    fake.assert_clean();
}

#[test]
fn each_setting_changes_its_own_field() {
    let mut fake = Fake::new("image-zoom").start();
    fake.change(json!({ "invert_scroll": false }));
    assert_eq!(fake.media_options.as_ref().unwrap()["invert_scroll"], json!(true));
    fake.change(json!({ "zoom_speed": 3.0 }));
    assert_eq!(fake.media_options.as_ref().unwrap()["zoom_speed"], json!(3.0));
    fake.change(json!({ "max_zoom": 40 }));
    assert_eq!(fake.media_options.as_ref().unwrap()["max_zoom"], json!(40.0));
    assert!(fake.refusals.is_empty(), "{:?}", fake.refusals);
    fake.assert_clean();
}

#[test]
fn wheel_zoom_off_takes_everything_back() {
    let mut fake = Fake::new("image-zoom").setting("wheel_zoom", json!(false)).start();
    assert_eq!(fake.media_options, None);
    fake.change(json!({ "wheel_zoom": true }));
    assert!(fake.media_options.is_some());
    fake.change(json!({ "wheel_zoom": false }));
    assert_eq!(fake.media_options, None);
    assert!(fake.refusals.is_empty());
    fake.assert_clean();
}

#[test]
fn draws_nothing() {
    let fake = Fake::new("image-zoom").start();
    assert!(fake.slots.is_empty());
    fake.assert_clean();
}
