//! Last Message Date in the helper: a full profile asks Discord's search once
//! for the person's newest message, the section shows its date, and the lookup
//! is kept.
use ports_harness::{Fake, ok, words};
use serde_json::{Value, json};

const ADA: &str = "discord:175928847299117063";
const SERVER: &str = "175928847299117001";
const AT: u64 = 1_710_338_700_000;

fn room() -> String {
    format!("discord:{SERVER}:42")
}

fn builder() -> ports_harness::Builder {
    Fake::new("last-message-date")
        .answer("app.locale", |_| ok(json!({ "locale": "en-GB", "utc_offset_minutes": 0 })))
        .answer("rooms.get", |payload| ok(json!({ "id": payload["room"], "name": "general", "network": "discord", "dm": false })))
        .answer("rooms.selected", |_| ok(json!({ "id": "discord:@me:900", "name": "Ada", "network": "discord", "dm": true })))
}

fn hit(message: &str, at: u64, body: &str) -> Value {
    json!({ "room": room(), "message": message, "author": ADA, "body": body, "at": at })
}

fn found(hits: Vec<Value>) -> Value {
    ok(json!({ "total": hits.len(), "hits": hits, "indexing": false }))
}

fn section(fake: &Fake) -> String {
    words(fake.person_slot("profile.section", ADA).expect("a section for Ada"))
}

#[test]
fn a_full_profile_shows_the_last_message() {
    let mut fake = builder().start();
    assert!(fake.slots.get("profile.section").is_none(), "nothing for everyone");
    let page = fake.slots["settings.page"].to_string();
    for key in ["full", "card", "date_format", "relative", "keep", "live"] {
        assert!(page.contains(key), "{key} on the page: {page}");
    }
    assert!(page.contains("Servers and DMs") && page.contains("scope.mode"), "the scope picker is on the page");

    fake.profile_open_full(ADA, Some(SERVER));
    let asked = fake.waiting("messages.search");
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0]["place"], SERVER);
    assert_eq!(asked[0]["query"], "from:175928847299117063");
    assert!(words(fake.person_slot("profile.section", ADA).unwrap()).contains("Looking up"));

    fake.finish("messages.search", found(vec![hit("d:9", AT, "see you  tomorrow"), hit("d:8", AT - 1000, "old")]));
    let tree = fake.person_slot("profile.section", ADA).unwrap().to_string();
    let shown = section(&fake);
    assert!(shown.contains("Last sent Message") && shown.contains("Mar 13, 2024"), "{shown}");
    assert!(tree.contains("\"calendar\"") && tree.contains("#general, Wednesday, 13 March 2024, 14:05"), "{tree}");
    assert!(!shown.contains("tomorrow") && !shown.contains("general\n"), "the channel line and the snippet are off: {shown}");
    fake.keep_drawings("last-message-date");

    // A press shows the message.
    fake.click("profile.section", "open", ADA);
    assert_eq!(fake.last("messages.jump_to"), json!({ "room": room(), "message": "d:9" }));

    // Kept: the same profile again asks Discord nothing.
    fake.clear();
    fake.profile_open_full(ADA, Some(SERVER));
    assert!(fake.called_with("messages.search").is_empty() && fake.waiting("messages.search").is_empty());
    assert!(section(&fake).contains("Mar 13, 2024"));
    fake.assert_clean();
}

#[test]
fn the_small_card_can_wait_for_a_press() {
    let mut fake = builder().setting("card", json!("button")).start();
    fake.profile_open(ADA, Some(SERVER));
    assert!(fake.waiting("messages.search").is_empty(), "no automatic search from a card");
    assert!(words(fake.person_slot("profile.section", ADA).unwrap()).contains("Look up"));
    fake.click("profile.section", "look", ADA);
    assert_eq!(fake.waiting("messages.search").len(), 1);
    fake.finish("messages.search", found(vec![hit("d:9", AT, "x")]));
    assert!(section(&fake).contains("Mar 13, 2024"));
    fake.assert_clean();
}

#[test]
fn the_card_and_full_settings_decide_what_is_asked() {
    let mut fake = builder().setting("card", json!("auto")).start();
    fake.profile_open(ADA, Some(SERVER));
    assert_eq!(fake.waiting("messages.search").len(), 1, "card: automatically");
    let mut fake = builder().setting("card", json!("off")).start();
    fake.profile_open(ADA, Some(SERVER));
    assert!(fake.person_slot("profile.section", ADA).is_none() && fake.waiting("messages.search").is_empty(), "card: not shown");
    let mut fake = builder().setting("full", json!(false)).start();
    fake.profile_open_full(ADA, Some(SERVER));
    assert!(fake.person_slot("profile.section", ADA).is_none() && fake.waiting("messages.search").is_empty(), "full profile off");
    fake.assert_clean();
}

#[test]
fn display_settings_change_the_line() {
    let mut fake = builder()
        .setting("date_format", json!("iso"))
        .setting("weekday", json!(true))
        .setting("time", json!("h24"))
        .setting("relative", json!("after"))
        .setting("channel", json!(true))
        .setting("snippet", json!(true))
        .setting("snippet_length", json!(12))
        .setting("title", json!("Last spoke"))
        .running_clock()
        .start();
    fake.profile_open_full(ADA, Some(SERVER));
    fake.finish("messages.search", found(vec![hit("d:9", AT, "see you  tomorrow at nine")]));
    let shown = section(&fake);
    assert!(shown.contains("Last spoke") && shown.contains("Wed, 2024-03-13, 14:05"), "{shown}");
    assert!(shown.contains("general") && shown.contains("see you to"), "{shown}");
    assert!(shown.contains("ago)"), "how long ago follows the date: {shown}");
    fake.assert_clean();
}

#[test]
fn a_dm_searches_the_open_conversation() {
    let mut fake = builder().start();
    fake.profile_open_full(ADA, None);
    assert_eq!(fake.waiting("messages.search")[0]["place"], "discord:@me:900");
    fake.finish("messages.search", ok(json!({ "total": 0, "hits": [], "indexing": false })));
    let shown = section(&fake);
    assert!(shown.contains("---"), "{shown}");

    // Outside a DM and a server there is nowhere to search.
    let mut fake = builder().answer("rooms.selected", |_| ok(json!({ "id": "discord:5:6", "name": "x", "network": "discord", "dm": false }))).start();
    fake.profile_open_full(ADA, None);
    assert!(fake.person_slot("profile.section", ADA).is_none() && fake.waiting("messages.search").is_empty());
    fake.assert_clean();
}

#[test]
fn the_scope_leaves_a_server_out() {
    let stored = json!({ "allow": false, "servers": [{ "id": SERVER, "name": "Rust", "icon": "" }], "channels": [] });
    let mut fake = builder().stored("scope", stored).start();
    fake.profile_open_full(ADA, Some(SERVER));
    assert!(fake.person_slot("profile.section", ADA).is_none() && fake.waiting("messages.search").is_empty());
    fake.profile_open_full(ADA, Some("175928847299117002"));
    assert_eq!(fake.waiting("messages.search").len(), 1, "another server is covered");
    fake.assert_clean();
}

#[test]
fn a_failed_search_is_quiet_and_can_be_tried_again() {
    let mut fake = builder().start();
    fake.profile_open_full(ADA, Some(SERVER));
    fake.finish("messages.search", json!({ "error": { "message": "You are being rate limited" } }));
    let shown = section(&fake);
    assert!(shown.contains("Couldn't be looked up") && shown.contains("Try again"), "{shown}");
    assert!(fake.called_with("ui.toast").is_empty(), "no toast for a failed search");
    fake.click("profile.section", "look", ADA);
    assert_eq!(fake.waiting("messages.search").len(), 1);
    fake.finish("messages.search", ok(json!({ "total": 0, "hits": [], "indexing": true })));
    assert!(section(&fake).contains("still indexing"));
    fake.click("profile.section", "look", ADA);
    fake.finish("messages.search", found(vec![hit("d:9", AT, "x")]));
    assert!(section(&fake).contains("Mar 13, 2024"));
    fake.assert_clean();
}

#[test]
fn one_search_at_a_time() {
    let mut fake = builder().start();
    let bob = "discord:175928847299117064";
    fake.profile_open_full(ADA, Some(SERVER));
    fake.profile_open_full(bob, Some(SERVER));
    assert_eq!(fake.waiting("messages.search").len(), 1, "Bob waits for Ada");
    fake.finish("messages.search", found(vec![hit("d:9", AT, "x")]));
    assert_eq!(fake.waiting("messages.search").len(), 1);
    assert_eq!(fake.waiting("messages.search")[0]["query"], "from:175928847299117064");
}

#[test]
fn kept_dates_follow_new_and_deleted_messages() {
    let mut fake = builder().start();
    fake.profile_open_full(ADA, Some(SERVER));
    fake.finish("messages.search", found(vec![hit("d:9", AT, "x")]));
    // A newer message from Ada in that server replaces the date.
    let newer = json!({ "id": "d:10", "room": format!("discord:{SERVER}:43"), "body": "later", "at": AT + 86_400_000, "author": { "id": ADA, "name": "Ada" } });
    fake.event("message_create", Some(&format!("discord:{SERVER}:43")), Some(ADA), false, newer);
    assert!(section(&fake).contains("Mar 14, 2024"), "{}", section(&fake));
    // Someone else's message changes nothing.
    let other = json!({ "id": "d:11", "room": format!("discord:{SERVER}:43"), "body": "x", "at": AT + 2 * 86_400_000, "author": { "id": "discord:175928847299117064", "name": "Bob" } });
    fake.event("message_create", Some(&format!("discord:{SERVER}:43")), Some("discord:175928847299117064"), false, other);
    assert!(section(&fake).contains("Mar 14, 2024"));
    // Deleting that last message clears the kept date: a profile opens to the button again.
    fake.event("message_delete", Some(&format!("discord:{SERVER}:43")), None, false, json!({ "id": "d:10" }));
    assert!(section(&fake).contains("Look up"), "{}", section(&fake));
    fake.clear();
    fake.profile_open_full(ADA, Some(SERVER));
    assert_eq!(fake.waiting("messages.search").len(), 1, "asked afresh");
    fake.assert_clean();
}

#[test]
fn live_off_keeps_the_date() {
    let mut fake = builder().setting("live", json!(false)).start();
    fake.profile_open_full(ADA, Some(SERVER));
    fake.finish("messages.search", found(vec![hit("d:9", AT, "x")]));
    let newer = json!({ "id": "d:10", "room": room(), "body": "later", "at": AT + 86_400_000, "author": { "id": ADA, "name": "Ada" } });
    fake.event("message_create", Some(&room()), Some(ADA), false, newer);
    assert!(section(&fake).contains("Mar 13, 2024"));
    fake.assert_clean();
}
