//! Polish Wording in the helper: what goes out is tidied by the switches.
use ports_harness::Fake;
use serde_json::json;

#[test]
fn apostrophes_by_default_and_more_when_asked() {
    let mut fake = Fake::new("polish-wording").start();
    assert_eq!(fake.send("discord:1:2", "i dont know")["changed"]["draft"]["body"], "i don't know");
    assert_eq!(fake.send("discord:1:2", "`dont` ok"), json!("unchanged"));
    fake.change(json!({ "capitals": true, "punctuate": true, "frequency": 100 }));
    assert_eq!(fake.send("discord:1:2", "i dont know. ok")["changed"]["draft"]["body"], "I don't know. Ok.");
    fake.change(json!({ "off": true }));
    assert_eq!(fake.send("discord:1:2", "i dont know"), json!("unchanged"));
    fake.assert_clean();
}

#[test]
fn the_settings_page_is_in_sections() {
    let fake = ports_harness::Fake::new("polish-wording").start();
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("settings_form") && page.contains("\"Sentences\""), "{page}");
    fake.keep_drawings("polish-wording-settings");
}
