//! Implicit Relationships in the helper: the rail button reads Discord's
//! affinities and lists the people who aren't friends, closest first.
use ports_harness::{Fake, ok, words};
use serde_json::json;

#[test]
fn the_closest_non_friends_are_listed() {
    let mut fake = Fake::new("implicit-relationships")
        .answer("people.get", |payload| match payload["person"].as_str() {
            Some("22") => ok(json!({ "id": "22", "name": "noa", "display_name": "Noa" })),
            _ => ok(json!(null)),
        })
        .start();
    fake.menu("open", "");
    let asked = fake.finish("relationships.affinities", ok(json!({ "users": [
        { "person": "11", "affinity": 0.9, "is_friend": true, "communication_probability": 0.9 },
        { "person": "22", "affinity": 0.5, "communication_probability": 0.6 },
        { "person": "33", "affinity": 0.4, "communication_probability": 0.2 }
    ] })));
    assert_eq!(asked, json!({ "of": "users", "detailed": true }));
    let shown = words(&fake.slots["dialog"]);
    assert!(shown.contains("Noa") && fake.slots["dialog"].to_string().contains(r#""description":"noa""#) && shown.contains("Unknown user") && !shown.contains("11"), "{shown}");
    assert!(shown.find("Noa").unwrap() < shown.find("Unknown user").unwrap());
    // Every row has a picture: Discord's default avatar when none is known.
    assert!(fake.slots["dialog"].to_string().contains("embed/avatars/0.png"), "{}", fake.slots["dialog"]);
    fake.keep_drawings("implicit-relationships");
    fake.click("dialog", "copy.0", "discord:1:2");
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "22" }));
    fake.click("dialog", "profile.1", "discord:1:2");
    assert_eq!(fake.last("ui.open_profile"), json!({ "person": "33" }));
    fake.assert_clean();
}
