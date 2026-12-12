//! better-blocked-users in the real plugin helper: starts clean with its settings read.
use ports_harness::Fake;
#[allow(unused_imports)]
use serde_json::json;

#[test]
fn starts_clean() {
    let fake = Fake::new("better-blocked-users").start();
    fake.assert_clean();
}

/// A run of blocked people's rows: the first keeps its place (and, once the run is known, says how many more hide),
/// the rows after it are hidden whole; a row of someone else, or the first row kept, is left alone.
#[test]
fn a_run_of_blocked_rows_folds_into_its_first() {
    let mut fake = Fake::new("better-blocked-users")
        .answer("people.blocked", |_| ports_harness::ok(json!([{ "id": "66", "name": "Troll", "username": "troll" }, { "id": "67", "name": "Spam", "username": "spam" }])))
        .start();
    let row = |message: &str, author: &str, previous: &str, previous_author: &str| {
        json!({ "room": "discord:1:2", "message": message, "author": author, "author_name": author, "body": "x", "body_raw": "x",
                "own": false, "pinned": false, "stickers": [], "previous_message": previous, "previous_author": previous_author,
                "first_of_group": previous_author != author })
    };
    fake.settle();
    assert!(fake.decorate_request(row("d:10", "66", "", "")).is_null(), "the first row kept: nothing above it");
    assert!(fake.decorate_request(row("d:11", "5", "d:10", "66")).is_null(), "someone else's row");
    assert!(fake.decorate_request(row("d:12", "66", "d:11", "5")).is_null(), "a blocked row after someone else's: the run's first, nothing to say yet");
    assert_eq!(fake.decorate_request(row("d:13", "67", "d:12", "66"))["hide"], true, "a blocked row after a blocked row hides whole");
    assert_eq!(fake.decorate_request(row("d:14", "66", "d:13", "67"))["hide"], true);
    fake.tick("regroup");
    let head = fake.decorate_request(row("d:12", "66", "d:11", "5"));
    assert_eq!(head["annotation"]["text"], "and 2 more blocked messages");
    fake.assert_clean();
    let mut off = Fake::new("better-blocked-users")
        .setting("group_messages", json!(false))
        .answer("people.blocked", |_| ports_harness::ok(json!([{ "id": "66", "name": "Troll", "username": "troll" }, { "id": "67", "name": "Spam", "username": "spam" }])))
        .start();
    assert!(off.decorate_request(row("d:13", "67", "d:12", "66")).is_null(), "off: every row as Yapfast shows it");
    off.assert_clean();
}
