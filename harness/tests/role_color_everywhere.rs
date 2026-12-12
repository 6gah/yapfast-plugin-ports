//! Role Color Everywhere in the helper: a member's colour is how their name
//! is coloured, in the places Yapfast doesn't colour itself.
use ports_harness::{Fake, ok};
use serde_json::json;

fn fake() -> Fake {
    Fake::new("role-color-everywhere")
        .answer("people.member", |payload| match payload["person"].as_str() {
            Some("1") => ok(json!({ "person": { "id": "1", "name": "a" }, "roles": [], "colour": 0x3498db })),
            _ => ok(json!({ "person": { "id": "2", "name": "b" }, "roles": [], "colour": null })),
        })
        .start()
}

#[test]
fn names_take_their_role_colour_where_yapfast_has_none() {
    let mut fake = fake();
    // Yapfast colours the author line and the member list itself: not here.
    assert_eq!(
        fake.identity("1", Some("9"), "a"),
        json!({ "name_colour": 0x3498db, "places": ["mention", "voice", "typing", "profile"] })
    );
    assert_eq!(fake.identity("2", Some("9"), "b"), json!(null));
    assert_eq!(fake.identity("1", None, "a"), json!(null), "no server, no role colour");
    fake.assert_clean();
}

#[test]
fn lightening_changes_yapfasts_own_colour_too() {
    let mut fake = fake();
    fake.change(json!({ "lighten": 50 }));
    // 0x3498db mixed half toward white, on every place including the two Yapfast colours.
    assert_eq!(
        fake.identity("1", Some("9"), "a"),
        json!({ "name_colour": 0x99cbed, "places": ["message", "mention", "member_list", "voice", "typing", "profile"] })
    );
    fake.assert_clean();
}

#[test]
fn each_place_has_its_own_switch() {
    for (key, left) in [
        ("mentions", json!(["voice", "typing", "profile"])),
        ("voice", json!(["mention", "typing", "profile"])),
        ("typing", json!(["mention", "voice", "profile"])),
        ("profile", json!(["mention", "voice", "typing"])),
    ] {
        let mut fake = fake();
        fake.change(json!({ key: false }));
        assert_eq!(fake.identity("1", Some("9"), "a")["places"], left, "{key} off");
        fake.assert_clean();
    }
}

#[test]
fn every_switch_off_answers_nothing_even_when_lightening() {
    let mut fake = fake();
    fake.change(json!({ "mentions": false, "voice": false, "typing": false, "profile": false, "lighten": 50 }));
    assert_eq!(fake.identity("1", Some("9"), "a"), json!(null));
    fake.change(json!({ "voice": true }));
    assert_eq!(fake.identity("1", Some("9"), "a")["places"], json!(["message", "member_list", "voice"]), "lightening still takes the author line");
    fake.assert_clean();
}
