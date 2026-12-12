//! Friend Notifications in the helper: a listed person's presence becomes a
//! notification and a toast; others, and turned-off states, say nothing.
use ports_harness::{Fake, ok, words};
use serde_json::json;

#[test]
fn listed_people_are_announced() {
    let mut fake = Fake::new("friend-notifications")
        .setting("people", json!([{ "id": "111111111111111111", "name": "Ada", "on": true }]))
        .answer("people.get", |_| ok(json!({ "id": "222222222222222222", "name": "bo" })))
        .start();
    fake.event("presence", Some("discord:1:2"), None, false, json!({ "person": "111111111111111111", "presence": "online" }));
    assert_eq!(fake.last("notify.send")["text"], "Ada changed status to online");
    assert!(fake.toasts.iter().any(|toast| toast.contains("Ada changed status to online")), "{:?}", fake.toasts);
    assert_eq!(fake.toast_cards.last().unwrap()["timeout_ms"], 5000, "Toast time, 5 seconds as the original");
    fake.event("presence", Some("discord:1:2"), None, false, json!({ "person": "111111111111111111", "presence": "idle" }));
    assert_eq!(fake.called_with("notify.send").len(), 1, "idle is off by default");
    fake.event("presence", Some("discord:1:2"), None, false, json!({ "person": "222222222222222222", "presence": "online" }));
    assert_eq!(fake.called_with("notify.send").len(), 1, "not listed");
    fake.menu("watch", "222222222222222222");
    fake.event("presence", Some("discord:1:2"), None, false, json!({ "person": "222222222222222222", "presence": "offline" }));
    assert_eq!(fake.last("notify.send")["text"], "bo changed status to offline");
    // A status's own message wins over Message.
    fake.change(json!({ "words_offline": "$user left", "quiet": 0 }));
    fake.event("presence", Some("discord:1:2"), None, false, json!({ "person": "222222222222222222", "presence": "online" }));
    fake.event("presence", Some("discord:1:2"), None, false, json!({ "person": "222222222222222222", "presence": "offline" }));
    assert_eq!(fake.last("notify.send")["text"], "bo left");
    fake.change(json!({ "words_offline": "" }));
    fake.command("friend-notifications", json!({}));
    let timelog = words(&fake.slots["dialog"]);
    assert!(!timelog.contains("111111111111111111") && !timelog.contains("[0") && !timelog.contains("[1") && !timelog.contains("[2"), "no ids or bracketed times in the timelog: {timelog}");
    assert!(timelog.contains("Status timelog") && timelog.contains("Ada changed status to online") && timelog.contains("Observed"), "{timelog}");
    assert_eq!(fake.storage["observed"]["people"][0]["id"], "111111111111111111", "the old People rows moved into the list");
    let page = words(&fake.slots["settings.page"]);
    assert!(page.contains("People") && page.contains("Statuses") && page.contains("Notification") && page.contains("Message per status"), "{page}");
    fake.change(json!({ "show_timestamp": true, "quiet": 0 }));
    fake.event("presence", Some("discord:1:2"), None, false, json!({ "person": "111111111111111111", "presence": "offline" }));
    assert!(fake.last("notify.send")["text"].as_str().unwrap().starts_with('['), "{}", fake.last("notify.send"));
    fake.keep_drawings("friend-notifications");
    fake.assert_clean();
}
