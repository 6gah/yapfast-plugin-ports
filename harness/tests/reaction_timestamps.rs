//! reaction-timestamps in the helper: reactions seen are timed, the message's menu opens the list with names and
//! times, a removed reaction loses its time, the settings change the words.
use ports_harness::{Fake, ok};
use serde_json::{Value, json};

const ROOM: &str = "discord:1400000000000000001:1400000000000000002";
const MSG: &str = "d:1400000000000000050";
const ADA: &str = "1400000000000000012";

fn start(settings: &[(&str, Value)]) -> Fake {
    let mut builder = Fake::new("reaction-timestamps")
        .answer("people.get", |_| ok(json!({ "id": "1400000000000000012", "name": "Ada", "username": "ada" })))
        .answer("app.locale", |_| ok(json!({ "locale": "en-GB", "utc_offset_minutes": 0 })));
    for (key, value) in settings {
        builder = builder.setting(key, value.clone());
    }
    builder.start()
}

fn react(fake: &mut Fake, kind: &str) {
    fake.event(kind, Some(ROOM), Some(ADA), false, json!({ "message": MSG, "key": "🔥", "emoji": "🔥", "person": ADA }));
}

fn dialog(fake: &Fake) -> String {
    fake.slots.get("dialog").map(Value::to_string).unwrap_or_default()
}

#[test]
fn starts_quiet() {
    let fake = start(&[]);
    fake.assert_clean();
}

#[test]
fn a_reaction_is_listed_with_who_and_when() {
    let mut fake = start(&[]);
    react(&mut fake, "reaction_add");
    fake.menu("times", MSG);
    let words = dialog(&fake);
    assert!(words.contains("Ada") && words.contains("ada at ") && words.contains("🔥"), "{words}");
    fake.assert_clean();
}

#[test]
fn a_removed_reaction_loses_its_time() {
    let mut fake = start(&[]);
    react(&mut fake, "reaction_add");
    react(&mut fake, "reaction_remove");
    fake.menu("times", MSG);
    assert!(dialog(&fake).contains("No times for this message"));
}

#[test]
fn an_unseen_message_says_so() {
    let mut fake = start(&[]);
    fake.menu("times", "d:1400000000000000099");
    assert!(dialog(&fake).contains("No times"));
}

#[test]
fn settings_change_the_words() {
    let mut fake = start(&[("show_date", json!(false)), ("show_seconds", json!(false)), ("clock", json!("12"))]);
    react(&mut fake, "reaction_add");
    fake.menu("times", MSG);
    let words = dialog(&fake);
    assert!(words.contains(" AM") || words.contains(" PM"), "{words}");
    assert!(!words.contains(" 202"), "no date: {words}");
}

#[test]
fn times_can_outlive_a_restart() {
    let mut fake = start(&[("remember_across_restarts", json!(true))]);
    react(&mut fake, "reaction_add");
    assert!(fake.storage.contains_key("stamps"));
}



#[test]
fn the_words_follow_the_language_as_the_originals_medium_format_does() {
    let seen = |locale: &'static str| {
        let mut fake = Fake::new("reaction-timestamps")
            .answer("people.get", |_| ok(json!({ "id": "1400000000000000012", "name": "Ada", "username": "ada" })))
            .answer("app.locale", move |_| ok(json!({ "locale": locale, "utc_offset_minutes": 0 })))
            .start();
        react(&mut fake, "reaction_add");
        fake.menu("times", MSG);
        dialog(&fake)
    };
    let us = seen("en-US");
    assert!(us.contains(" AM") || us.contains(" PM"), "12 hours in US English: {us}");
    let months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    assert!(months.iter().any(|m| us.contains(&format!("at {m} "))), "month first in US English: {us}");
    let gb = seen("en-GB");
    assert!(!gb.contains(" AM") && !gb.contains(" PM"), "24 hours elsewhere: {gb}");
}
