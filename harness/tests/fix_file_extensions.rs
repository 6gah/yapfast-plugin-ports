//! Fix File Extensions in the helper: an upload is renamed, or left alone.
use ports_harness::Fake;
use serde_json::json;

#[test]
fn uploads_are_renamed_by_the_list() {
    let mut fake = Fake::new("fix-file-extensions").start();
    let outcome = fake.upload("discord:1:2", "holiday.avi", 5000, 1);
    assert_eq!(outcome["changed"]["attachment"]["name"], "holiday.mp4", "{outcome}");
    assert_eq!(fake.upload("discord:1:2", "cat.png", 5000, 2), json!("unchanged"));
    fake.assert_clean();
}

#[test]
fn own_rules_win_and_the_list_can_go() {
    let mut fake = Fake::new("fix-file-extensions")
        .setting("defaults", json!(false))
        .setting("rules", json!([{ "from": "dat", "to": ".txt" }]))
        .start();
    assert_eq!(fake.upload("discord:1:2", "notes.DAT", 10, 1)["changed"]["attachment"]["name"], "notes.txt");
    assert_eq!(fake.upload("discord:1:2", "a.avi", 10, 2), json!("unchanged"));
}
