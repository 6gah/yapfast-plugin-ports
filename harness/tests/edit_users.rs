//! Edit Users in the helper: listed and menu-edited people are answered with
//! their new looks; everyone else is left alone.
use ports_harness::{Fake, words};
use serde_json::json;

const ADA: &str = "111111111111111111";
const BO: &str = "222222222222222222";

#[test]
fn edits_are_how_people_look() {
    let mut fake = Fake::new("edit-users")
        .setting("people", json!([{ "id": ADA, "name": "Countess", "colour": "#ff8800", "avatar": "", "banner": "", "pronouns": "she/her" }]))
        .answer("people.get", |_| ports_harness::ok(json!({ "id": BO, "name": "bo", "display_name": "Bo", "avatar": "https://cdn.discordapp.com/avatars/b.png" })))
        .start();
    assert_eq!(fake.identity(ADA, None, "ada"), json!({ "display_name": "Countess", "name_colour": 0xff8800, "pronouns": "she/her" }));
    assert_eq!(fake.identity(BO, None, "bo"), json!(null));
    fake.menu("edit", BO);
    let dialog = words(&fake.slots["dialog"]);
    assert!(dialog.contains("Local user settings") && dialog.contains("Bo") && !dialog.contains(BO), "{dialog}");
    fake.set_widget("dialog", "name", "Bobby", "discord:1:2");
    fake.set_widget("dialog", "colour", "#00ff00", "discord:1:2");
    fake.keep_drawings("edit-users");
    fake.click("dialog", "save", "discord:1:2");
    assert_eq!(fake.storage["edits"][BO]["name"], "Bobby");
    assert_eq!(fake.identity(BO, Some("9"), "bo"), json!({ "display_name": "Bobby", "name_colour": 0x00ff00 }));
    // The old list moved into the edits once, and both are Changed Users.
    assert_eq!(fake.storage["edits"][ADA]["name"], "Countess");
    let listed: Vec<&str> = fake.storage["changed"]["people"].as_array().unwrap().iter().map(|p| p["id"].as_str().unwrap()).collect();
    assert_eq!(listed, [ADA, BO]);
    fake.assert_clean();
}

#[test]
fn the_page_lists_changed_users_and_picks_people_by_name() {
    let mut fake = Fake::new("edit-users")
        .answer("people.friends", |_| ports_harness::ok(json!([{ "id": BO, "name": "bo", "display_name": "Bo", "avatar": "https://cdn.discordapp.com/avatars/b.png" }])))
        .answer("people.get", |_| ports_harness::ok(json!({ "id": BO, "name": "bo", "display_name": "Bo", "avatar": "https://cdn.discordapp.com/avatars/b.png" })))
        .start();
    fake.input(json!({ "kind": "widget", "slot": "settings.page", "id": "#opened", "value": "", "subject": "" }));
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains(r#""options":["servers","dms"]"#) && page.contains("in_voice") && words(&fake.slots["settings.page"]).contains("Change users in") && !page.contains(r#""people""#), "{page}");
    assert!(words(&fake.slots["settings.page"]).contains("Edit a person"));
    // Picking Bo opens Local user settings; saved, Bo is a Changed User.
    fake.set_widget("settings.page", "changed.pick", "Bo", "");
    fake.click("settings.page", "changed.add", "");
    assert!(words(&fake.slots["dialog"]).contains("Local user settings"));
    fake.set_widget("dialog", "colour", "#0f", "");
    fake.set_widget("dialog", "colour", "#00ff00", "");
    fake.click("dialog", "save", "");
    assert_eq!(fake.storage["edits"][BO]["colour"], "#00ff00", "half-typed codes aren't kept");
    assert_eq!(fake.storage["changed"]["people"][0]["name"], "Bo");
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("Changed Users \u{b7} 1") && page.contains("#00ff00") && page.contains("Reset all"), "{page}");
    fake.keep_drawings("edit-users-page");
    // Reset all asks first.
    fake.click("settings.page", "reset_all", "");
    assert!(words(&fake.slots["dialog"]).contains("Are you sure you want to reset all Users?"));
    fake.click("dialog", "reset_all_yes", "");
    assert!(fake.storage["edits"].as_object().unwrap().is_empty());
    assert!(fake.identity(BO, None, "bo").is_null());
    fake.assert_clean();
}

#[test]
fn each_place_has_its_own_switch() {
    let edit = json!([{ "id": ADA, "name": "Countess", "colour": "", "avatar": "", "banner": "", "pronouns": "" }]);
    let mut fake = Fake::new("edit-users").setting("people", edit).start();
    let all = fake.identity(ADA, Some("9"), "ada");
    assert_eq!(all, json!({ "display_name": "Countess" }), "every place on names none");
    for (key, place) in [("in_messages", "message"), ("in_mentions", "mention"), ("in_members", "member_list"), ("in_voice", "voice"), ("in_typing", "typing"), ("in_profile", "profile")] {
        fake.change(json!({ key: false }));
        let places = fake.identity(ADA, Some("9"), "ada")["places"].clone();
        let places: Vec<&str> = places.as_array().unwrap().iter().map(|p| p.as_str().unwrap()).collect();
        assert_eq!(places.len(), 5, "{key}: {places:?}");
        assert!(!places.contains(&place), "{key} off leaves out {place}: {places:?}");
        fake.change(json!({ key: true }));
    }
    fake.change(json!({ "in_messages": false, "in_mentions": false, "in_members": false, "in_voice": false, "in_typing": false, "in_profile": false }));
    assert_eq!(fake.identity(ADA, Some("9"), "ada"), json!(null), "every place off changes nobody");
    fake.assert_clean();
}
