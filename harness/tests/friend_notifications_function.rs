//! Friend Notifications, function pass: real presence payloads (bare ids, friend flag, member-list
//! room) and the text of the notification that reaches `notify.send`.
use ports_harness::{Fake, ok, real, words};
use serde_json::json;

fn friend(person: &str, presence: &str, name: &str) -> serde_json::Value {
    json!({ "person": person, "presence": presence, "name": name, "friend": true })
}

fn member(person: &str, presence: &str, name: &str) -> serde_json::Value {
    json!({ "person": person, "presence": presence, "name": name })
}

fn fake(settings: &[(&str, serde_json::Value)]) -> Fake {
    let mut builder = Fake::new("friend-notifications")
        .stored("observed", json!({ "allow": true, "people": [{ "id": real::ALICE, "name": "Alice" }] }))
        .setting("quiet", json!(0))
        .answer("people.get", |payload| {
            assert!(!payload["person"].as_str().unwrap().contains("discord:"), "people.get finds bare ids only: {payload}");
            ok(json!({ "id": real::BOB, "name": "Bob" }))
        });
    for (key, value) in settings {
        builder = builder.setting(key, value.clone());
    }
    builder.start()
}

fn texts(fake: &Fake) -> Vec<String> {
    fake.called_with("notify.send").iter().map(|c| c["text"].as_str().unwrap().to_owned()).collect()
}

#[test]
fn a_listed_friends_status_is_announced_in_words() {
    let mut fake = fake(&[("dnd", json!(true))]);
    fake.event("presence", None, None, false, friend(real::ALICE, "online", "Alice"));
    assert_eq!(texts(&fake), ["Alice changed status to online"]);
    // The same person from the open server's member list (room set, no friend flag): same bare id, still listed.
    let room = real::room(real::GUILD, real::CHANNEL);
    fake.event("presence", Some(&room), None, false, member(real::ALICE, "dnd", "Alice"));
    assert_eq!(texts(&fake).last().unwrap(), "Alice changed status to do not disturb", "{:?}", texts(&fake));
    for text in texts(&fake) {
        assert!(!text.contains(real::ALICE) && !text.contains("discord:"), "{text}");
    }
    // Someone not listed says nothing.
    fake.event("presence", None, None, false, friend(real::BOB, "online", "Bob"));
    assert_eq!(texts(&fake).len(), 2);
}

#[test]
fn the_status_toggles_and_everyone_switch_what_is_announced() {
    let mut fake = fake(&[("offline", json!(false)), ("idle", json!(true)), ("everyone", json!(true))]);
    fake.event("presence", None, None, false, friend(real::ALICE, "offline", "Alice"));
    assert!(texts(&fake).is_empty(), "offline off");
    fake.event("presence", None, None, false, friend(real::ALICE, "idle", "Alice"));
    assert_eq!(texts(&fake), ["Alice changed status to idle"]);
    // Everyone: Bob is not listed but is announced by the name the event carries.
    fake.event("presence", None, None, false, friend(real::BOB, "online", "Bob"));
    assert_eq!(texts(&fake).last().unwrap(), "Bob changed status to online");
    // A stranger without a name: looked up with a bare id, never `User <id>` shown when the lookup works.
    let stranger = "1206166457415639077";
    fake.event("presence", None, None, false, member(stranger, "online", ""));
    assert_eq!(fake.last("people.get"), json!({ "person": stranger }));
    assert!(!texts(&fake).last().unwrap().contains(stranger), "{:?}", texts(&fake));
}

#[test]
fn friends_anywhere_and_how_and_the_words() {
    let mut fake = fake(&[("friends_anywhere", json!(false)), ("how", json!("toast"))]);
    fake.event("presence", None, None, false, friend(real::ALICE, "online", "Alice"));
    assert!(texts(&fake).is_empty() && fake.toasts.is_empty(), "friends anywhere off: the friend feed with no room is ignored");
    let room = real::room(real::GUILD, real::CHANNEL);
    fake.event("presence", Some(&room), None, false, member(real::ALICE, "online", "Alice"));
    assert!(texts(&fake).is_empty(), "how = toast: no notification");
    assert!(fake.toasts.iter().any(|toast| toast.contains("Alice changed status to online")), "{:?}", fake.toasts);
    fake.change(json!({ "dnd": true, "how": "notify", "words": "$user is now $status", "friends_anywhere": true }));
    fake.event("presence", None, None, false, friend(real::ALICE, "dnd", "Alice"));
    assert_eq!(texts(&fake), ["Alice is now do not disturb"]);
}

#[test]
fn the_user_menu_target_is_a_bare_id_and_adds_then_removes() {
    let mut fake = fake(&[]);
    fake.menu("watch", &real::menu_person(real::BOB));
    assert_eq!(fake.storage["observed"]["people"].as_array().unwrap().len(), 2);
    fake.event("presence", None, None, false, friend(real::BOB, "online", "Bob"));
    assert_eq!(texts(&fake).last().unwrap(), "Bob changed status to online");
    fake.menu("watch", &real::menu_person(real::BOB));
    assert_eq!(fake.storage["observed"]["people"].as_array().unwrap().len(), 1);
}
