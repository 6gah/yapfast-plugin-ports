//! Copy Status URLs with the real shapes: bare person from the menu, MemberView
//! (flattened person, `activity` = custom status), ProfileView activities/connections.
use ports_harness::{Fake, ok, pending, real};
use serde_json::json;

fn members() -> serde_json::Value {
    ok(json!([
        { "id": real::BOB, "name": "bob", "display_name": "Bob", "own": false, "bot": false, "server": real::GUILD, "roles": [], "activity": "https://not-bob.example/x" },
        { "id": real::ALICE, "name": "alice", "display_name": "Alice", "own": false, "bot": false, "server": real::GUILD, "roles": [], "presence": "online", "activity": "live on https://twitch.tv/alice!" },
    ]))
}

fn profile() -> serde_json::Value {
    ok(json!({ "id": real::ALICE, "name": "Alice", "username": "alice", "created_ms": 1, "bio": "site https://alice.dev",
        "connections": [{ "kind": "github", "name": "alice", "verified": true, "url": "https://github.com/alice" }],
        "activities": [{ "kind": "streaming", "name": "Twitch", "url": "https://www.twitch.tv/alice", "details": "gaming" }] }))
}

#[test]
fn the_right_persons_status_and_links_reach_the_clipboard() {
    let mut fake = Fake::new("copy-status-urls").answer("people.members", |_| members()).answer("people.profile", |_| pending("p")).start();
    // The menu's target is the BARE snowflake; the member list names people bare too.
    fake.menu("copy", &real::menu_person(real::ALICE));
    assert_eq!(fake.waiting("people.profile"), vec![json!({ "person": real::ALICE })]);
    fake.change(json!({ "streams": true, "status_text": true, "connections": true, "bio": true, "one_copy": false }));
    fake.finish("people.profile", profile());
    let dialog = ports_harness::words(&fake.slots["dialog"]);
    assert!(dialog.contains("https://twitch.tv/alice") && dialog.contains("https://www.twitch.tv/alice") && dialog.contains("https://github.com/alice") && dialog.contains("https://alice.dev"), "{dialog}");
    assert!(!dialog.contains("not-bob"), "another member's status never mixes in: {dialog}");
    fake.click("dialog", "copy.all", "");
    let text = fake.last("clipboard.write")["text"].as_str().unwrap().to_owned();
    assert_eq!(text.lines().count(), 4, "{text}");
    assert!(text.lines().all(|l| l.starts_with("https://")), "{text}");
    assert!(!text.contains("discord:") && !text.contains("d:"), "{text}");
    fake.assert_clean();
}

/// A prefixed id (a timeline author) still finds the person in the bare member list.
#[test]
fn a_prefixed_target_still_finds_the_member() {
    let mut fake = Fake::new("copy-status-urls").answer("people.members", |_| members()).answer("people.profile", |_| pending("p")).start();
    fake.menu("copy", &real::person_id(real::ALICE));
    fake.finish("people.profile", ok(json!({ "id": real::ALICE, "name": "Alice", "username": "alice", "created_ms": 1 })));
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "https://twitch.tv/alice" }));
}

#[test]
fn the_source_settings_switch_what_is_copied() {
    let mut fake = Fake::new("copy-status-urls").answer("people.members", |_| members()).answer("people.profile", |_| pending("p")).start();
    // Defaults: streams + status text only.
    fake.menu("copy", real::ALICE);
    fake.finish("people.profile", profile());
    assert!(ports_harness::words(&fake.slots["dialog"]).contains("twitch"), "two links, listed");
    fake.change(json!({ "streams": false, "status_text": false, "connections": false, "bio": false }));
    fake.toasts.clear();
    fake.menu("copy", real::ALICE);
    fake.finish("people.profile", profile());
    assert!(fake.toasts.iter().any(|t| t.contains("has no links")), "{:?}", fake.toasts);
}
