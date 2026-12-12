//! Keyword Notify with real shapes: live `body` is Discord's raw text (`<@id>`, `<:e:id>`, `<t:..>`),
//! the person reads the toast and the system notification, so they must read as words; the
//! open room may never have been announced to the plugin; lists compare bare ids.
use ports_harness::real::{self, Part::*};
use ports_harness::{Fake, ok, words};
use serde_json::json;

fn room() -> String {
    real::room(real::GUILD, real::CHANNEL)
}

fn start(extra: &[(&str, serde_json::Value)]) -> Fake {
    let mut b = Fake::new("keyword-notify")
        .setting("keywords", json!([{ "find": "party", "ignore_case": true, "bots": true, "only_in": "", "never_in": "", "priority": "blacklist" }]))
        .answer("rooms.get", |_| ok(real::room_view(&real::room(real::GUILD, real::CHANNEL), "general")))
        .answer("rooms.selected", |_| ok(real::room_view(&real::room(real::GUILD, real::CHANNEL), "general")))
        .answer("servers.list", |_| ok(json!([{ "id": real::GUILD, "name": "The Hangout" }])));
    for (k, v) in extra {
        b = b.setting(k, v.clone());
    }
    b.start()
}

fn arrive(fake: &mut Fake, parts: &[real::Part]) {
    let view = real::message(&room(), real::MESSAGE, real::ALICE, "Alice", parts);
    fake.event("message_create", Some(&room()), Some(real::ALICE), false, view);
}

#[test]
fn the_toast_and_the_notification_read_as_words_not_discord_markup() {
    let mut fake = start(&[("also_system", json!(true))]);
    arrive(&mut fake, &[Text("party for "), User { id: real::BOB, name: "Bob" }, Text(" "), Emoji { name: "wave", id: real::EMOJI, animated: false }, Text(" at "), Time { unix: 1_767_225_600, style: "R", shown: "x" }, Text(" in "), Channel { id: real::CHANNEL, name: "general" }]);
    let toast = fake.slots["toast"].to_string();
    let sent = fake.last("notify.send").to_string();
    let log = fake.storage["log"].to_string();
    for text in [&toast, &sent, &log] {
        assert!(!text.contains("<@") && !text.contains("<:") && !text.contains("<t:") && !text.contains("<#") && !text.contains(real::BOB) && !text.contains(real::EMOJI), "{text}");
    }
    assert!(toast.contains(":wave:") && toast.contains("party for"), "{toast}");
}

#[test]
fn skip_open_knows_the_open_room_even_without_room_selected() {
    let mut fake = start(&[("skip_open", json!(true))]);
    arrive(&mut fake, &[Text("party in the room I am looking at")]);
    assert!(fake.slots.get("toast").is_none_or(|t| t.is_null() || !t.to_string().contains("party")), "{:?}", fake.slots.get("toast"));
    // another room still toasts
    let other = real::room(real::GUILD, real::THREAD);
    let view = real::message(&other, real::MESSAGE, real::ALICE, "Alice", &[Text("party elsewhere")]);
    fake.event("message_create", Some(&other), Some(real::ALICE), false, view);
    assert!(fake.slots["toast"].to_string().contains("party elsewhere"));
}

#[test]
fn the_lists_match_bare_ids_of_live_authors_and_servers() {
    let mut fake = Fake::new("keyword-notify")
        .stored("entries", json!([{ "find": "party", "ignore_case": true, "ignore_bots": true,
            "whitelist": [{ "id": real::ALICE, "name": "Alice", "kind": "person" }], "blacklist": [{ "id": real::GUILD, "name": "The Hangout", "kind": "server" }], "whitelist_first": false }]))
        .answer("rooms.get", |_| ok(real::room_view(&real::room(real::GUILD, real::CHANNEL), "general")))
        .start();
    arrive(&mut fake, &[Text("party")]);
    assert!(fake.slots.get("toast").is_none_or(|t| t.is_null()), "whitelisted person and blacklisted server: the blacklist wins");
}
