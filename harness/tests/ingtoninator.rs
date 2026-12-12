//! Ingtoninator in the helper: one word of a send gets its ending, the switch turns it off.
use ports_harness::{Fake, words};
use serde_json::json;

#[test]
fn a_send_gets_one_word_changed() {
    let mut fake = Fake::new("ingtoninator").start();
    assert!(words(&fake.slots["composer"]).contains("Ingtoninator Enabled"));
    let outcome = fake.send("discord:1:2", "the cat sat");
    let body = outcome["changed"]["draft"]["body"].as_str().unwrap().to_owned();
    assert_eq!(body.matches("ington").count(), 1, "{body}");
    assert!(body.starts_with("the") || body.contains("ington"));
    assert_eq!(fake.send("discord:1:2", "a e `x`"), json!("unchanged"));
    fake.assert_clean();
}

#[test]
fn the_switch_and_settings_decide() {
    let mut fake = Fake::new("ingtoninator").setting("suffix", json!("ing")).setting("words", json!(2)).start();
    let body = fake.send("discord:1:2", "red hat bat")["changed"]["draft"]["body"].as_str().unwrap().to_owned();
    assert_eq!(body.matches("ing").count(), 2, "{body}");
    fake.click("composer", "toggle", "discord:1:2");
    assert_eq!(fake.last("settings.set"), json!({ "key": "is_enabled", "value": false }), "the button flips Is Enabled");
    assert_eq!(fake.send("discord:1:2", "red hat"), json!("unchanged"));
    fake.assert_clean();
}

#[test]
fn drawn_for_the_screenshots() {
    let mut fake = Fake::new("ingtoninator").start();
    assert!(fake.slots.contains_key("composer"));
    let button = &fake.slots["composer"]["rows"][0]["cells"][0];
    assert_eq!(button["icon"], "star");
    assert!(button.get("tone").is_none(), "plain while on");
    // The drawing the screenshots keep is the off one: the same star on a red wash.
    fake.click("composer", "toggle", "discord:1:2");
    let button = &fake.slots["composer"]["rows"][0]["cells"][0];
    assert_eq!((button["icon"].clone(), button["selected"].clone(), button["tone"].clone()), (json!("star"), json!(true), json!("danger")));
    fake.assert_clean();
    fake.keep_drawings("ingtoninator");
}

#[test]
fn the_old_stored_state_moves_into_is_enabled() {
    let mut fake = Fake::new("ingtoninator").stored("on", json!(false)).start();
    assert_eq!(fake.last("settings.set"), json!({ "key": "is_enabled", "value": false }));
    assert!(words(&fake.slots["composer"]).contains("Ingtoninator Disabled"));
    assert_eq!(fake.send("discord:1:2", "red hat"), json!("unchanged"));
    fake.assert_clean();

    let mut fake = Fake::new("ingtoninator").setting("start_on", json!(false)).start();
    assert_eq!(fake.last("settings.set"), json!({ "key": "is_enabled", "value": false }), "or Start Enabled when nothing was stored");
    fake.assert_clean();
}
