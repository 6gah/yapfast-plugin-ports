//! Preview Message in the helper: the button reads the draft and opens a
//! preview of it.
use ports_harness::{Fake, ok, words};
use serde_json::json;

#[test]
fn the_button_previews_the_draft() {
    let mut fake = Fake::new("preview-message")
        .answer("composer.get_draft", |_| ok(json!("**Hello** _there_, see `code`")))
        .start();
    assert!(fake.slots.contains_key("composer"));
    fake.click("composer", "preview", "discord:1:2");
    assert_eq!(fake.last("composer.get_draft"), json!({ "room": "discord:1:2" }));
    let dialog = words(&fake.slots["dialog"]);
    assert!(dialog.contains("**Hello** _there_") && dialog.contains("29 characters"), "{dialog}");
    fake.keep_drawings("preview-message");
    fake.assert_clean();
}

#[test]
fn a_banner_when_asked_and_a_toast_for_nothing() {
    let mut fake = Fake::new("preview-message")
        .setting("where", json!("banner"))
        .answer("composer.get_draft", |_| ok(json!("")))
        .start();
    fake.click("composer", "preview", "discord:1:2");
    assert!(!fake.slots.contains_key("banner"));
    assert_eq!(fake.toasts, ["Nothing to preview yet"]);
}
