//! Hide Messages in the helper: a message or a whole conversation is hidden
//! from the menu or the hover bar, /unhide brings it back.
use ports_harness::Fake;
use serde_json::json;

fn quiet(answer: &serde_json::Value) -> bool {
    answer.is_null() || answer.as_object().is_some_and(|o| o.keys().all(|key| key == "body"))
}

#[test]
fn hiding_and_unhiding() {
    let mut fake = Fake::new("hide-messages").start();
    assert!(quiet(&fake.decorate("discord:1:2", "d:1", "7", "hi", false)));
    fake.click("message.actions", "hide", "d:1");
    assert_eq!(fake.decorate("discord:1:2", "d:1", "7", "hi", false)["hide"], json!(true));
    assert!(quiet(&fake.decorate("discord:1:2", "d:2", "7", "hi", false)));
    fake.menu("hide", "3");
    assert_eq!(fake.decorate("discord:1:2", "d:3", "7", "hi", false)["hide"], json!(true), "a bare id is the same message");
    fake.menu("hide_room", "discord:1:9");
    assert_eq!(fake.decorate("discord:1:9", "d:50", "7", "hi", false)["hide"], json!(true));
    fake.keep_drawings("hide-messages");
    assert!(fake.command("hidden", json!({}))["notice"]["text"].as_str().unwrap().contains("2 messages and 1 conversations"));
    fake.command("unhide", json!({}));
    assert!(quiet(&fake.decorate("discord:1:2", "d:1", "7", "hi", false)));
    assert!(fake.called_with("ui.redecorate").len() >= 4);
    fake.assert_clean();
}
