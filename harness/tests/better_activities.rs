//! Better Activities in the helper: marks in the member list from what the
//! list says people are doing. Yapfast's own profile already shows every
//! activity, so the plugin draws nothing on a profile and has no activities
//! dialog.
use ports_harness::{Fake, ok, words};
use serde_json::json;

const ADA: &str = "discord:175928847299117063";
const BOB: &str = "discord:275928847299117063";
const EVE: &str = "discord:375928847299117063";

fn start() -> ports_harness::Builder {
    Fake::new("better-activities")
        .answer("people.members", |_| {
            ok(json!([
                { "id": ADA, "name": "Ada", "roles": [], "activity": "Playing Factorio" },
                { "id": BOB, "name": "Bob", "roles": [], "activity": "Listening to Spotify" },
                { "id": EVE, "name": "Eve", "roles": [], "activity": "feeling great" }
            ]))
        })
        .answer("people.friends", |_| ok(json!([{ "id": BOB, "name": "Bob", "avatar": "" }])))
}

#[test]
fn marks_and_what_is_left_out() {
    let mut fake = start().start();
    let on = fake.member(ADA, "Ada", false, &[]);
    assert!(!on.is_null(), "playing icons start on, as in the original: {on}");
    assert!(fake.slots.get("profile.section").is_none(), "no profile section: Yapfast's profile shows every activity");
    let ada = fake.member(ADA, "Ada", false, &[]);
    assert_eq!((ada["icon"].as_str(), ada["look"].as_str(), ada["tone"].as_str()), (Some("gamepad"), Some("plain"), Some("success")));
    assert_eq!(fake.member(BOB, "Bob", false, &[])["icon"], "music");
    assert!(fake.member(EVE, "Eve", false, &[]).is_null(), "a custom status is no activity");
    assert!(fake.member(ADA, "Ada", true, &[]).is_null(), "bots are left out");
    assert!(fake.called_with("app.now").is_empty(), "a member badge never asks the app for the time");
    // The list is read once for a burst of rows.
    assert_eq!(fake.called_with("people.members").len(), 1);
    // Read again for the next burst, once its timer says the last is stale.
    fake.tick("stale");
    fake.member(ADA, "Ada", false, &[]);
    fake.member(BOB, "Bob", false, &[]);
    assert_eq!(fake.called_with("people.members").len(), 2);

    // A profile opening or the old activities menu draws and asks nothing.
    let manifest = include_str!("../../plugins/better-activities/yapfast-plugin.json");
    assert!(!manifest.contains("profile_open") && !manifest.contains("\"activities\"") && !manifest.contains("images.web"), "{manifest}");
    assert!(fake.called_with("people.profile").is_empty());

    // Spotify's mark can be turned off, and someone left out from their menu.
    fake.change(json!({ "spotify": false, "names": true }));
    assert!(fake.member(BOB, "Bob", false, &[]).is_null());
    fake.menu("hide", ADA);
    assert_eq!(fake.storage["ignored_people"][0]["id"], ADA);
    assert!(fake.member(ADA, "Ada", false, &[]).is_null());

    // The page picks activities to leave out from those seen.
    fake.input(json!({ "kind": "widget", "slot": "settings.page", "id": "#opened", "value": "", "subject": "" }));
    let page = words(&fake.slots["settings.page"]);
    assert!(page.contains("Leave an activity out") && page.contains("Factorio"), "{page}");
    for caption in ["Member list", "Which activities get an icon"] {
        assert!(page.contains(caption), "{caption}: {page}");
    }
    assert!(!page.contains("Profile"), "no profile settings: {page}");
    assert!(!fake.slots["settings.page"].to_string().contains("render_gifs"));
    fake.keep_drawings("better-activities-page");
    fake.set_widget("settings.page", "pick.activities", "Factorio", "");
    fake.click("settings.page", "add.activities", "");
    assert_eq!(fake.storage["ignored_activities"][0], "Factorio");
    fake.click("settings.page", "remove.people.0", "");
    assert!(fake.storage["ignored_people"].as_array().unwrap().is_empty());
    assert!(fake.member(ADA, "Ada", false, &[]).is_null(), "Factorio is left out now");
    fake.assert_clean();
}
