//! Block Keywords in the helper: a message that says a listed word is hidden,
//! the tester on the settings page shows what matches.
use ports_harness::{Fake, words};
use serde_json::json;

#[test]
fn own_messages_are_blocked_by_default() {
    let mut fake = Fake::new("block-keywords").setting("words", json!("spoiler")).start();
    assert_eq!(fake.decorate("discord:1:2", "d:1", "me", "a spoiler", true)["hide"], json!(true), "ChatFilter's Filters/Blocks your own Messages is on");
    fake.assert_clean();
}

fn quiet(answer: &serde_json::Value) -> bool {
    answer.is_null() || answer.as_object().is_some_and(|o| o.keys().all(|key| key == "body"))
}

#[test]
fn listed_words_hide_the_row() {
    let mut fake = Fake::new("block-keywords").setting("words", json!("spoiler, [a,b]+x")).start();
    assert_eq!(fake.decorate("discord:1:2", "d:1", "7", "big SPOILER ahead", false)["hide"], json!(true));
    assert!(quiet(&fake.decorate("discord:1:2", "d:2", "7", "nothing here", false)));
    assert!(quiet(&fake.decorate("discord:1:2", "d:3", "7", "spoilers", false)), "a whole word only");
    fake.change(json!({ "regex": true }));
    assert_eq!(fake.decorate("discord:1:2", "d:4", "7", "aabx", false)["hide"], json!(true) , "a pattern now");
    fake.change(json!({ "regex": false, "own": false }));
    assert!(quiet(&fake.decorate("discord:1:2", "d:5", "me", "spoiler", true)), "your own are left alone");
    assert!(fake.called_with("ui.redecorate").len() >= 2, "a changed setting asks again");
    fake.change(json!({ "exact": false }));
    assert_eq!(fake.decorate("discord:1:2", "d:6", "7", "spoilers", false)["hide"], json!(true), "Exact off: inside longer words too");
    fake.change(json!({ "exact": true }));
    fake.change(json!({ "regex": true }));
    fake.set_widget("settings.page", "probe", "a spoiler", "");
    let page = words(&fake.slots["settings.page"]);
    assert!(page.contains("Regex Helper") && page.contains("Matches") && page.contains("spoiler"), "{page}");
    fake.keep_drawings("block-keywords");
    fake.assert_clean();
}
