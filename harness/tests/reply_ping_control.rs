//! Reply Ping Control in the helper: a reply's `reply_ping` is set from the
//! lists (people, roles), the bot and everyone-else choices, and where it
//! works; the settings page draws the lists; nothing happens unasked.
use ports_harness::{Fake, ok, pending, words};
use serde_json::{Value, json};

const ROOM: &str = "discord:10:11";
const OTHER: &str = "discord:20:21";
const ANN: &str = "1400000000000000021";
const BOT: &str = "1400000000000000022";
const ME: &str = "1400000000000000001";

fn author(id: &str) -> Value {
    match id {
        ANN => json!({ "id": ANN, "name": "ann", "display_name": "Ann" }),
        BOT => json!({ "id": BOT, "name": "robo", "bot": true }),
        _ => json!({ "id": ME, "name": "me", "own": true }),
    }
}

fn builder() -> ports_harness::Builder {
    // Message d:5 is Ann's, d:6 the bot's, d:7 the account's own, d:8 one Yapfast must fetch.
    Fake::new("reply-ping-control")
        .answer("messages.get", |payload| match payload["message"].as_str() {
            Some("d:5") => ok(json!({ "id": "d:5", "room": payload["room"], "body": "hi", "at": 1, "author": author(ANN) })),
            Some("d:6") => ok(json!({ "id": "d:6", "room": payload["room"], "body": "beep", "at": 1, "author": author(BOT) })),
            Some("d:7") => ok(json!({ "id": "d:7", "room": payload["room"], "body": "me", "at": 1, "author": author(ME) })),
            _ => pending("later"),
        })
        .answer("account.me", |_| ok(json!({ "id": ME, "name": "me" })))
        .answer("composer.reply_ping", |_| ok(json!(true)))
        .answer("people.member", |_| ok(json!({ "roles": ["900"] })))
        .answer("rooms.list", |_| ok(json!([{ "id": ROOM, "name": "general", "network": "discord", "server": "10" }, { "id": OTHER, "name": "memes", "network": "discord", "server": "20" }])))
        .answer("servers.list", |_| pending("later"))
}

fn ping(outcome: &Value) -> Option<bool> {
    outcome["changed"]["draft"]["reply_ping"].as_bool()
}

fn reply(fake: &mut Fake, to: &str, ping_on: bool) -> Value {
    fake.send_reply(ROOM, "ok", to, ping_on)
}

fn person_list(id: &str) -> Value {
    json!({ "allow": true, "people": [{ "id": id, "name": "Ann" }] })
}

#[test]
fn starts_with_no_settings_and_changes_nothing() {
    let mut fake = builder().start();
    assert_eq!(reply(&mut fake, "d:5", true), json!("unchanged"));
    assert_eq!(reply(&mut fake, "d:5", false), json!("unchanged"));
    assert_eq!(fake.send(ROOM, "not a reply"), json!("unchanged"));
    assert!(fake.toasts.is_empty() && fake.notices.is_empty(), "nothing said unasked");
    assert!(fake.called_with("messages.send").is_empty());
    fake.assert_clean();
}

#[test]
fn the_page_draws_the_lists() {
    let fake = builder().start();
    let page = words(&fake.slots["settings.page"]);
    for wanted in ["Never ping these people", "Always ping these people", "Never ping people with these roles", "Always ping people with these roles", "Where it works"] {
        assert!(page.contains(wanted), "{wanted} missing: {page}");
    }
    fake.keep_drawings("reply-ping-control");
    let tree = fake.slots["settings.page"].to_string();
    for key in ["others", "bots", "skip_own", "notify"] {
        assert!(tree.contains(key), "setting {key} is not in the form: {tree}");
    }
    fake.assert_clean();
}

#[test]
fn people_lists() {
    let mut fake = builder().stored("never", person_list(ANN)).start();
    assert_eq!(ping(&reply(&mut fake, "d:5", true)), Some(false));
    assert_eq!(reply(&mut fake, "d:5", false), json!("unchanged"), "already off");
    assert_eq!(reply(&mut fake, "d:6", true), json!("unchanged"), "someone not listed");
    let mut fake = builder().stored("always", person_list(ANN)).start();
    assert_eq!(ping(&reply(&mut fake, "d:5", false)), Some(true));
    assert_eq!(reply(&mut fake, "d:5", true), json!("unchanged"));
    let mut fake = builder().stored("always", person_list(ANN)).stored("never", person_list(ANN)).start();
    assert_eq!(ping(&reply(&mut fake, "d:5", true)), Some(false), "never beats always");
}

#[test]
fn roles_lists() {
    let role = json!({ "allow": true, "roles": [{ "server": "10", "id": "900", "name": "Mods" }] });
    let mut fake = builder().stored("never_roles", role.clone()).start();
    assert_eq!(ping(&reply(&mut fake, "d:5", true)), Some(false));
    assert_eq!(fake.last("people.member"), json!({ "server": "10", "person": ANN }));
    assert_eq!(ping(&fake.send_reply(OTHER, "ok", "d:5", true)), None, "a role of another server doesn't count");
    let mut fake = builder().stored("always_roles", role).start();
    assert_eq!(ping(&reply(&mut fake, "d:5", false)), Some(true));
}

#[test]
fn everyone_else_and_bots() {
    let mut fake = builder().setting("others", json!("never")).start();
    assert_eq!(ping(&reply(&mut fake, "d:5", true)), Some(false));
    assert_eq!(ping(&reply(&mut fake, "d:6", true)), Some(false));
    fake.change(json!({ "others": "always" }));
    assert_eq!(ping(&reply(&mut fake, "d:5", false)), Some(true));
    fake.change(json!({ "bots": "never" }));
    assert_eq!(ping(&reply(&mut fake, "d:6", true)), Some(false));
    assert_eq!(ping(&reply(&mut fake, "d:5", false)), Some(true), "people still follow the other choice");
    fake.assert_clean();
}

#[test]
fn replies_to_yourself() {
    let mut fake = builder().setting("others", json!("never")).start();
    assert_eq!(reply(&mut fake, "d:7", true), json!("unchanged"));
    fake.change(json!({ "skip_own": false }));
    assert_eq!(ping(&reply(&mut fake, "d:7", true)), Some(false));
}

#[test]
fn where_it_works() {
    let scope = |allow: bool| json!({ "allow": allow, "servers": [{ "id": "10", "name": "One" }], "channels": [] });
    let mut fake = builder().setting("others", json!("never")).stored("scope", scope(false)).start();
    assert_eq!(reply(&mut fake, "d:5", true), json!("unchanged"), "server 10 is listed as an exception");
    assert_eq!(ping(&fake.send_reply(OTHER, "ok", "d:5", true)), Some(false));
    let mut fake = builder().setting("others", json!("never")).stored("scope", scope(true)).start();
    assert_eq!(ping(&reply(&mut fake, "d:5", true)), Some(false));
    assert_eq!(fake.send_reply(OTHER, "ok", "d:5", true), json!("unchanged"));
}

#[test]
fn a_message_yapfast_must_fetch_is_left_alone() {
    let mut fake = builder().setting("others", json!("never")).start();
    assert_eq!(reply(&mut fake, "d:8", true), json!("unchanged"));
    fake.assert_clean();
}

#[test]
fn it_says_so_unless_turned_off() {
    let mut fake = builder().setting("others", json!("never")).start();
    reply(&mut fake, "d:5", true);
    assert_eq!(fake.toasts, vec!["Not pinging Ann".to_owned()]);
    fake.change(json!({ "notify": false }));
    reply(&mut fake, "d:5", true);
    assert_eq!(fake.toasts.len(), 1, "off: nothing more said");
    fake.assert_clean();
}

fn quiet_builder() -> ports_harness::Builder {
    // d:30 is Ann's reply to my d:7, d:31 her reply to the bot's d:6, d:32 her plain message, d:33 a reply to a message Yapfast must fetch.
    builder().stored("quiet_from", person_list(ANN)).answer("messages.get", |payload| {
        let msg = |id: &str, author: Value, reply_to: Option<&str>| {
            let mut m = json!({ "id": id, "room": payload["room"], "body": "x", "at": 1, "author": author });
            if let Some(r) = reply_to {
                m["reply_to"] = json!(r);
            }
            ok(m)
        };
        match payload["message"].as_str() {
            Some("d:30") => msg("d:30", author(ANN), Some("d:7")),
            Some("d:31") => msg("d:31", author(ANN), Some("d:6")),
            Some("d:32") => msg("d:32", author(ANN), None),
            Some("d:33") => msg("d:33", author(ANN), Some("d:99")),
            Some("d:7") => msg("d:7", author(ME), None),
            Some("d:6") => msg("d:6", author(BOT), None),
            Some("d:5") => msg("d:5", author(ANN), None),
            _ => pending("later"),
        }
    })
}

fn note(fake: &mut Fake, message: &str, author: &str) -> Value {
    // d:30 replies to me, d:31 to the bot, the rest to nobody (or to a message Discord didn't send).
    let reply_author = match message {
        "d:30" => ME,
        "d:31" => BOT,
        _ => "",
    };
    fake.notification(json!({ "room": ROOM, "message": message, "author": author, "author_name": "Ann", "title": "Ann", "mention": true, "reply_author": reply_author, "reply_author_name": "x" }))
}

fn kept_back(outcome: &Value) -> bool {
    outcome["changed"]["notification"]["show"] == json!(false)
}

#[test]
fn a_listed_persons_reply_to_you_is_kept_back() {
    let mut fake = quiet_builder().start();
    assert!(kept_back(&note(&mut fake, "d:30", ANN)), "Ann replied to me");
    assert_eq!(note(&mut fake, "d:31", ANN), json!("unchanged"), "a reply to somebody else");
    assert_eq!(note(&mut fake, "d:32", ANN), json!("unchanged"), "not a reply");
    assert_eq!(note(&mut fake, "d:33", ANN), json!("unchanged"), "the original is not held");
    assert_eq!(note(&mut fake, "d:30", BOT), json!("unchanged"), "somebody not listed");
    assert_eq!(note(&mut fake, "d:99", ANN), json!("unchanged"), "the message is not held");
    fake.assert_clean();
}

#[test]
fn incoming_replies_follow_where_it_works() {
    let scope = |allow: bool| json!({ "allow": allow, "servers": [{ "id": "10", "name": "One" }], "channels": [] });
    let mut fake = quiet_builder().stored("scope", scope(false)).start();
    assert_eq!(note(&mut fake, "d:30", ANN), json!("unchanged"), "server 10 is an exception");
    let mut fake = quiet_builder().stored("scope", scope(true)).start();
    assert!(kept_back(&note(&mut fake, "d:30", ANN)));
}

#[test]
fn the_page_has_the_incoming_replies_section() {
    let fake = builder().start();
    let page = words(&fake.slots["settings.page"]);
    assert!(page.contains("Incoming replies") && page.contains("Don't notify me of their replies"), "{page}");
}

fn started(fake: &mut Fake, message: &str, author: &str, ping: bool) {
    fake.event("reply_start", Some(ROOM), Some(author), author == ME, json!({ "room": ROOM, "message": message, "author": author, "author_name": "Ann", "own": author == ME, "ping": ping }));
}

#[test]
fn a_reply_starting_sets_the_reply_bars_at() {
    let mut fake = builder().stored("never", person_list(ANN)).start();
    started(&mut fake, "d:5", ANN, true);
    assert_eq!(fake.called_with("composer.reply_ping"), vec![json!({ "room": ROOM, "ping": false })]);
    started(&mut fake, "d:5", ANN, false);
    started(&mut fake, "d:6", BOT, true);
    assert_eq!(fake.called_with("composer.reply_ping").len(), 1, "already so, or nobody listed");
    let mut always = builder().stored("always", person_list(ANN)).start();
    started(&mut always, "d:5", ANN, false);
    assert_eq!(always.called_with("composer.reply_ping"), vec![json!({ "room": ROOM, "ping": true })]);
    always.assert_clean();
}
