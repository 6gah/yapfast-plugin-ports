//! Text Replace in the real helper: its rules change a draft on its way out
//! and an edit, leave code alone, and its command shows a dry run.

use ports_harness::Fake;
use serde_json::json;

fn rules() -> serde_json::Value {
    json!([
        { "find": "teh", "replace": "the", "regex": false, "case": false, "word": true, "only_if": "", "on": true },
        { "find": "(\\d+)c\\b", "replace": "${1}°C", "regex": true, "case": false, "word": false, "only_if": "", "on": true },
        { "find": "x", "replace": "y", "regex": false, "case": false, "word": false, "only_if": "", "on": false }
    ])
}

#[test]
fn a_draft_is_sent_with_the_rules_applied() {
    let mut fake = Fake::new("text-replace").setting("rules", rules()).start();
    let outcome = fake.send("discord:1:2", "teh weather is 20c, see `teh` x");
    assert_eq!(
        outcome["changed"]["draft"]["body"],
        "the weather is 20°C, see `teh` x",
        "{outcome}"
    );
    assert_eq!(fake.send("discord:1:2", "nothing to do"), json!("unchanged"));
    fake.assert_clean();
}

#[test]
fn edits_follow_their_switch_and_dms_theirs() {
    let mut fake = Fake::new("text-replace")
        .setting("rules", rules())
        .setting("edits", json!(false))
        .setting("skip_dms", json!(true))
        .start();
    let edit = fake.hook(
        "message_pre_edit",
        json!({ "draft": { "room": "discord:1:2", "body": "teh", "attachments": [] } }),
    );
    assert_eq!(edit, json!("unchanged"));
    assert_eq!(fake.send("discord:@me:3", "teh"), json!("unchanged"));
    assert_eq!(fake.send("discord:1:2", "teh")["changed"]["draft"]["body"], "the");
}

#[test]
fn the_command_is_a_dry_run() {
    let mut fake = Fake::new("text-replace").setting("rules", rules()).start();
    let outcome = fake.command("replace-test", json!({ "text": "teh end" }));
    assert_eq!(outcome["notice"]["text"], "Would send: the end");
    assert!(fake.called_with("messages.send").is_empty());
}

#[test]
fn the_page_tests_rules_and_exports_them() {
    let mut fake = Fake::new("text-replace")
        .setting("rules", rules())
        .answer("files.save", |_| ports_harness::ok(json!({ "saved": true, "name": "textreplace-rules.json" })))
        .start();
    let page = ports_harness::words(&fake.slots["settings.page"]);
    assert!(page.contains("Test rules") && !page.contains("Result"), "no result before a test: {page}");
    fake.set_widget("settings.page", "test", "teh 5c", "");
    assert!(fake.slots["settings.page"].to_string().contains("the 5°C") && fake.slots["settings.page"].to_string().contains("Result"), "{}", fake.slots["settings.page"]);
    fake.click("settings.page", "export", "");
    let saved = fake.last("files.save");
    assert_eq!(saved["name"], "textreplace-rules.json");
    assert!(saved["text"].as_str().unwrap().contains("\"stringRules\""));
    assert_eq!(fake.toasts.last().unwrap(), "Exported your rules");
    fake.keep_drawings("text-replace");
    fake.assert_clean();
}
