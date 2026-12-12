//! Notification Volume in the helper: a message notification's answer sets how loud its sound plays, as the
//! settings say (one slider, or one per kind), the scope limits where, and a notification the plugin leaves alone
//! comes back unchanged.
use ports_harness::Fake;
use ports_harness::real::{DM_CHANNEL, GUILD, CHANNEL};
use serde_json::{Value, json};

fn server() -> String {
    format!("discord:{GUILD}:{CHANNEL}")
}

fn dm() -> String {
    format!("discord:@me:{DM_CHANNEL}")
}

fn note(fake: &mut Fake, room: &str, mention: bool) -> Value {
    let direct = room.starts_with("discord:@me");
    fake.notification(json!({ "room": room, "direct": direct, "mention": mention, "title": if direct { "Ann" } else { "Ann in #general (Friends)" } }))
}

fn volume(outcome: &Value) -> Option<u64> {
    outcome["changed"]["notification"]["volume"].as_u64()
}

#[test]
fn starts_at_a_hundred_and_leaves_sounds_alone() {
    let mut fake = Fake::new("notification-volume").start();
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("Different volumes") && page.contains("Where the volume is changed"), "{page}");
    assert_eq!(note(&mut fake, &server(), false), json!("unchanged"));
    fake.keep_drawings("notification-volume");
    fake.assert_clean();
}

#[test]
fn one_slider_sets_the_volume_of_every_message() {
    let mut fake = Fake::new("notification-volume").setting("notification_volume", json!(35)).start();
    assert_eq!(volume(&note(&mut fake, &server(), false)), Some(35));
    assert_eq!(volume(&note(&mut fake, &dm(), false)), Some(35));
    assert_eq!(volume(&note(&mut fake, &dm(), true)), Some(35));
    fake.keep_drawings("notification-volume");
    fake.assert_clean();
}

#[test]
fn zero_mutes_the_sound_but_the_notification_still_shows() {
    let mut fake = Fake::new("notification-volume").setting("notification_volume", json!(0)).start();
    let outcome = note(&mut fake, &server(), false);
    assert_eq!(volume(&outcome), Some(0));
    assert_eq!(outcome["changed"]["notification"]["show"], json!(true), "{outcome}");
    fake.keep_drawings("notification-volume");
    fake.assert_clean();
}

#[test]
fn each_kind_has_its_own_volume_when_asked() {
    let mut fake = Fake::new("notification-volume")
        .setting("per_kind", json!(true))
        .setting("dm_volume", json!(20))
        .setting("mention_volume", json!(80))
        .setting("server_volume", json!(50))
        .start();
    assert_eq!(volume(&note(&mut fake, &dm(), false)), Some(20));
    assert_eq!(volume(&note(&mut fake, &server(), false)), Some(50));
    assert_eq!(volume(&note(&mut fake, &server(), true)), Some(80));
    fake.keep_drawings("notification-volume");
    fake.assert_clean();
}

#[test]
fn a_held_back_notification_is_left_as_it_is() {
    let mut fake = Fake::new("notification-volume").setting("notification_volume", json!(10)).start();
    let outcome = fake.notification(json!({ "show": false }));
    assert_eq!(outcome, json!("unchanged"));
    let quiet = fake.notification(json!({ "quiet": true }));
    assert_eq!(quiet, json!("unchanged"));
    fake.keep_drawings("notification-volume");
    fake.assert_clean();
}
