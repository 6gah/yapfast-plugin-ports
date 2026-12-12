//! Unindent in the helper: sends and edits lose the indentation of their blocks.
use ports_harness::Fake;
use serde_json::json;

#[test]
fn a_block_is_unindented_on_send_and_edit() {
    let mut fake = Fake::new("unindent").start();
    let sent = fake.send("discord:1:2", "```py\n    if x:\n        y\n```");
    assert_eq!(sent["changed"]["draft"]["body"], "```py\nif x:\n    y\n```");
    assert_eq!(fake.send("discord:1:2", "plain `  code`"), json!("unchanged"));
    let edit = fake.hook("message_pre_edit", json!({ "draft": { "room": "discord:1:2", "body": "```\n  a\n```", "attachments": [] } }));
    assert_eq!(edit["changed"]["draft"]["body"], "```\na\n```");
    fake.assert_clean();
}

#[test]
fn edits_follow_their_switch() {
    let mut fake = Fake::new("unindent").setting("edits", json!(false)).start();
    let edit = fake.hook("message_pre_edit", json!({ "draft": { "room": "discord:1:2", "body": "```\n  a\n```", "attachments": [] } }));
    assert_eq!(edit, json!("unchanged"));
}
