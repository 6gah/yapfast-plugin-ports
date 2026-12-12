//! IRC Colors in the helper: everyone gets a stable colour, a seed or a
//! setting changes it, and a person with a role colour can be left alone.
use ports_harness::{Fake, ok};
use serde_json::json;

#[test]
fn colours_are_stable_and_follow_the_settings() {
    let mut fake = Fake::new("irc-colors")
        .answer("people.member", |payload| match payload["person"].as_str() {
            Some("222222222222222222") => ok(json!({ "id": "222222222222222222", "name": "bo", "roles": ["1"], "colour": 0xff0000 })),
            _ => ok(json!({ "id": "x", "name": "x", "roles": [] })),
        })
        .start();
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("\"Colors\"") && page.contains("\"Who gets one\"") && page.contains("only_dms"), "{page}");
    let a = fake.identity("111111111111111111", Some("s1"), "ada");
    let again = fake.identity("111111111111111111", Some("s1"), "ada");
    assert_eq!(a, again);
    assert!(a["name_colour"].as_u64().unwrap() > 0);
    let b = fake.identity("222222222222222222", Some("s1"), "bo");
    assert_ne!(a, b);
    fake.change(json!({ "seed": "shuffle" }));
    assert_ne!(fake.identity("111111111111111111", Some("s1"), "ada"), a);
    assert!(!fake.called_with("identity.refresh").is_empty(), "a changed setting asks again");
    fake.change(json!({ "only_uncoloured": true }));
    assert!(fake.identity("222222222222222222", Some("s1"), "bo").is_null(), "a role colour stays");
    assert!(!fake.identity("111111111111111111", Some("s1"), "ada").is_null());
    fake.change(json!({ "only_dms": true }));
    assert!(fake.identity("111111111111111111", Some("s1"), "ada").is_null());
    assert!(!fake.identity("111111111111111111", None, "ada").is_null());
    fake.keep_drawings("irc-colors");
    fake.assert_clean();
}
