//! Hide Media, function pass: real item ids are kept by their digits and decorate finds them again.
use ports_harness::{Fake, real};
use serde_json::json;

#[test]
fn toggle_by_the_hover_bar_item_then_decorate_by_the_same_item() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let item = real::message_id(real::MESSAGE);
    let mut fake = Fake::new("hide-media").start();
    fake.click("message.actions", "toggle", &item);
    assert_eq!(fake.storage["ids"], json!([real::MESSAGE]), "kept bare");
    let d = fake.decorate(&room, &item, "Alice", "look", false);
    assert_eq!(d["hide_media"], true, "{d}");
    // A different message is untouched.
    assert!(fake.decorate(&room, &real::message_id("1400000000000000002"), "Alice", "x", false).is_null());
    // An own message sent this session still decorates by its `d:` item (decorate always uses the item).
    fake.click("message.actions", "toggle", &item);
    assert!(fake.decorate(&room, &item, "Alice", "look", false).is_null(), "toggled back");
    assert_eq!(fake.storage["ids"], json!([]));
    fake.assert_clean();
}

#[test]
fn the_placeholder_and_the_button_settings() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let item = real::message_id(real::MESSAGE);
    let mut fake = Fake::new("hide-media").stored("ids", json!([real::MESSAGE])).setting("placeholder", json!(false)).start();
    let d = fake.decorate(&room, &item, "Alice", "x", false);
    assert_eq!(d["hide_media"], true);
    assert!(d.get("tree").is_none(), "no placeholder when off: {d}");
    fake.change(json!({ "placeholder": true, "button": false }));
    assert!(fake.decorate(&room, &item, "Alice", "x", false)["tree"].is_object());
    assert!(!fake.slots.contains_key("message.actions"));
    // The oldest are dropped past the cap (min 50).
    fake.change(json!({ "button": true, "most": 50 }));
    for n in 0..60u64 {
        fake.click("message.actions", "toggle", &real::message_id(&format!("14000000000001{n:05}")));
    }
    assert_eq!(fake.storage["ids"].as_array().unwrap().len(), 50);
}
