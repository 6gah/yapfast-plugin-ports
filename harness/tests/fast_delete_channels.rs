//! fast-delete-channels in the real plugin helper: the switch marks the open server's channel rows with a trash button;
//! a press on one asks Yapfast to delete that channel (channels.delete); with Ask before deleting on, a dialog comes first.
use ports_harness::{Fake, ok};
use serde_json::json;

fn rooms() -> serde_json::Value {
    ok(json!([
        { "id": "discord:1:10", "name": "general", "network": "discord", "server": "discord:1" },
        { "id": "discord:2:20", "name": "other", "network": "discord", "server": "discord:2" },
        { "id": "discord:@me:30", "name": "ann", "network": "discord", "dm": true }
    ]))
}

fn start(confirm: bool) -> Fake {
    Fake::new("fast-delete-channels")
        .answer("rooms.list", |_| rooms())
        .answer("rooms.selected", |_| ok(json!({ "id": "discord:1:10", "name": "general", "network": "discord", "server": "discord:1" })))
        .setting("confirm", json!(confirm))
        .start()
}

#[test]
fn starts_clean() {
    let fake = Fake::new("fast-delete-channels").start();
    fake.assert_clean();
}

#[test]
fn the_switch_marks_only_the_open_servers_channels_and_a_press_deletes() {
    let mut fake = start(false);
    fake.change(json!({ "show_trash": true }));
    let marks: Vec<String> = fake.called_with("ui.mark_row").iter().map(|m| m["room"].as_str().unwrap_or("").to_owned()).collect();
    assert_eq!(marks, vec!["discord:1:10".to_owned()], "{marks:?}");
    fake.input(json!({ "kind": "widget", "slot": "channel.rows", "id": "trash", "value": "", "subject": "discord:1:10" }));
    assert_eq!(fake.called_with("channels.delete"), vec![json!({ "room": "discord:1:10" })]);
    fake.assert_clean();
}

#[test]
fn ask_before_deleting_waits_for_the_dialog() {
    let mut fake = start(true);
    fake.input(json!({ "kind": "widget", "slot": "channel.rows", "id": "trash", "value": "", "subject": "discord:1:10" }));
    assert!(fake.called_with("channels.delete").is_empty());
    fake.click("dialog", "delete_yes", "");
    assert_eq!(fake.called_with("channels.delete").len(), 1);
    fake.assert_clean();
}
