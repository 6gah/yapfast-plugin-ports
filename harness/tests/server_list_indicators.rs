//! server-list-indicators in the helper: the rail buttons carry the online friend count and the server count in their
//! pills and tooltips; the mode hides the other; idle and Do Not Disturb count by setting.
use ports_harness::{Fake, ok};
use serde_json::{Value, json};

const A: &str = "1400000000000000012";
const B: &str = "1400000000000000013";
const C: &str = "1400000000000000014";

fn fake(mode: &str) -> Fake {
    Fake::new("server-list-indicators")
        .setting("mode", json!(mode))
        .answer("servers.list", |_| ok(json!([{ "id": "discord:1", "name": "One" }, { "id": "discord:2", "name": "Two" }, { "id": "discord:3", "name": "Three" }])))
        .answer("people.friends", |_| ok(json!([{ "id": A, "name": "Ada" }, { "id": B, "name": "Bo" }, { "id": C, "name": "Cy" }])))
        .answer("people.platforms", |_| ok(json!([{ "id": A, "platforms": { "desktop": "online" } }, { "id": B, "platforms": { "mobile": "idle" } }, { "id": C, "platforms": {} }])))
        .start()
}

fn mark(fake: &Fake, which: &str) -> Option<Value> {
    fake.place("rail_item", which).cloned()
}

#[test]
fn the_friends_button_counts_whoever_is_online() {
    let fake = fake("friend");
    let friends = mark(&fake, "friends").expect("marked");
    assert_eq!(friends["tooltip"], "2 online");
    assert_eq!(friends["badges"][0]["text"], "2");
    assert_eq!(mark(&fake, "servers").unwrap()["hidden"], true);
    fake.assert_clean();
}

#[test]
fn the_servers_button_counts_servers() {
    let fake = fake("server");
    assert_eq!(mark(&fake, "servers").unwrap()["tooltip"], "3 servers");
    assert_eq!(mark(&fake, "friends").unwrap()["hidden"], true);
    fake.assert_clean();
}

#[test]
fn both_shows_both() {
    let fake = fake("both");
    assert_eq!(mark(&fake, "friends").unwrap()["badges"][0]["text"], "2");
    assert_eq!(mark(&fake, "servers").unwrap()["badges"][0]["text"], "3");
    fake.assert_clean();
}

#[test]
fn idle_friends_count_only_when_asked() {
    let fake = Fake::new("server-list-indicators")
        .setting("count_idle", json!(false))
        .answer("people.friends", |_| ok(json!([{ "id": A, "name": "Ada" }, { "id": B, "name": "Bo" }])))
        .answer("people.platforms", |_| ok(json!([{ "id": A, "platforms": { "desktop": "online" } }, { "id": B, "platforms": { "mobile": "idle" } }])))
        .start();
    assert_eq!(mark(&fake, "friends").unwrap()["badges"][0]["text"], "1");
    fake.assert_clean();
}

#[test]
fn a_failed_read_is_quiet() {
    let fake = Fake::new("server-list-indicators").start();
    assert!(mark(&fake, "friends").is_some_and(|m| m.get("badges").is_none()));
    fake.assert_clean();
}
