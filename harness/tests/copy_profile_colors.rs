//! Copy Profile Colors in the helper: the person's row reads their profile
//! (answered later, as Discord answers it) and copies its theme colours.
use ports_harness::{Fake, ok, pending, words};
use serde_json::json;

const ROOM: &str = "discord:111111111111111111:222222222222222222";
const ADA: &str = "343383572805058560";

#[test]
fn the_colours_are_copied() {
    let mut fake = Fake::new("copy-profile-colors").answer("people.profile", |_| pending("profile")).start();
    fake.event("room_selected", Some(ROOM), None, true, json!({ "id": ROOM, "name": "general", "network": "discord" }));
    fake.menu("main", ADA);
    assert_eq!(fake.waiting("people.profile"), vec![json!({ "person": ADA })]);
    fake.finish("people.profile", ok(json!({ "id": ADA, "name": "Ada", "username": "ada", "created_ms": 1, "theme_colours": [1052945, 6631526] })));
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "Primary-color #101111, Secondary-Color #653066" }));
    assert!(fake.toasts.iter().any(|t| t == "Profile colors copied to clipboard!"));

    // The server profile's, in the open server.
    fake.change(json!({ "format": "css", "upper": true }));
    fake.menu("server", ADA);
    assert_eq!(fake.waiting("people.profile"), vec![json!({ "person": ADA, "server": "111111111111111111" })]);
    fake.finish("people.profile", ok(json!({ "id": ADA, "name": "Ada", "username": "ada", "created_ms": 1, "theme_colours": [16711680, 255] })));
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "linear-gradient(#FF0000, #0000FF)" }));

    // No theme: the banner colour, or nothing when that's off.
    fake.menu("main", ADA);
    fake.finish("people.profile", ok(json!({ "id": ADA, "name": "Ada", "username": "ada", "created_ms": 1, "accent": 5793266 })));
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "#5865F2" }));
    fake.change(json!({ "accent": false }));
    fake.clear();
    fake.menu("main", ADA);
    fake.finish("people.profile", ok(json!({ "id": ADA, "name": "Ada", "username": "ada", "created_ms": 1, "accent": 5793266 })));
    assert!(fake.called_with("clipboard.write").is_empty());
    assert!(fake.toasts.iter().any(|t| t.starts_with("No profile colors found!")));
    fake.assert_clean();
}

#[test]
fn every_form_to_pick_from() {
    let mut fake = Fake::new("copy-profile-colors").answer("people.profile", |_| pending("profile")).setting("format", json!("pick")).start();
    fake.menu("main", ADA);
    fake.finish("people.profile", ok(json!({ "id": ADA, "name": "Ada", "username": "ada", "created_ms": 1, "theme_colours": [1052945, 6631526] })));
    let shown = words(&fake.slots["dialog"]);
    assert!(shown.contains("#101111") && shown.contains("rgb(101, 48, 102)") && shown.contains("hsl(") && shown.contains("Primary-color"), "{shown}");
    fake.keep_drawings("copy-profile-colors");
    fake.click("dialog", "copy.1", "");
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "rgb(16, 17, 17)" }));
    fake.assert_clean();
}
