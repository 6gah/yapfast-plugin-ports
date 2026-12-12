//! Mod View Lite with the real host's shapes: the person menu names a member
//! by the bare snowflake, the open room comes from `room_selected` (server bare), and
//! `messages.search` takes the bare server; what it copies is
//! Discord's own id and mention.
use ports_harness::real;
use ports_harness::{Fake, ok, words};
use serde_json::json;

const KICK: u64 = 1 << 1;

fn fake(search_only_prefixed: bool) -> Fake {
    let room = real::room(real::GUILD, real::CHANNEL);
    let view = real::room_view(&room, "general");
    let selected = view.clone();
    Fake::new("mod-view-lite")
        .answer("app.locale", |_| ok(json!({ "locale": "en-GB", "utc_offset_minutes": 0 })))
        .answer("rooms.selected", move |_| ok(selected.clone()))
        .answer("rooms.list", move |_| ok(json!([view.clone()])))
        .answer("servers.list", |_| ok(json!([{ "id": real::GUILD, "name": "Den", "muted": false, "permissions": KICK.to_string() }])))
        .answer("servers.details", |_| ok(json!({ "roles": [
            { "id": real::ROLE, "name": "Mods", "colour": 0x2ecc71, "position": 2, "permissions": KICK.to_string(), "mentionable": false, "managed": false }
        ], "emojis": [], "stickers": [], "permissions": "0" })))
        .answer("people.member", |payload| {
            if payload["person"] == real::BOB && payload["server"] == real::GUILD {
                ok(json!({ "id": real::BOB, "name": "Bob", "roles": [real::ROLE], "presence": "online" }))
            } else {
                ok(serde_json::Value::Null)
            }
        })
        .answer("people.profile", |_| ok(json!({ "id": real::BOB, "name": "Bob", "created_ms": 1_753_876_800_000u64, "joined_ms": 1_757_894_400_000u64, "role_names": ["Mods"], "mutual_servers": [] })))
        .answer("messages.search", move |payload| {
            // The host: a place is a room id or the guild, bare or `discord:<guild>`.
            let place = payload["place"].as_str().unwrap_or_default();
            if search_only_prefixed && !place.starts_with("discord:") {
                return json!({ "error": { "message": format!("{place} isn't a Discord conversation or server to search") } });
            }
            ok(json!({ "total": 3, "hits": [], "indexing": false }))
        })
        .start()
}

#[test]
fn the_panel_reads_by_the_ids_the_host_takes() {
    let mut fake = fake(false);
    assert!(fake.slots.get("menu.user").is_some_and(|tree| words(tree).contains("Open in Mod View")), "Kick lets the account open it");
    fake.click("menu.user", "open", &real::menu_person(real::BOB));
    assert_eq!(fake.called_with("people.member"), [json!({ "server": real::GUILD, "person": real::BOB })]);
    assert_eq!(fake.last("people.profile")["person"], real::BOB);
    assert_eq!(fake.called_with("messages.search").len(), 1, "one search on open");
    fake.click("aside", "count", real::BOB);
    let searches = fake.called_with("messages.search");
    assert_eq!(searches.len(), 4, "the Count press asks the other three: {searches:?}");
    for search in &searches {
        assert_eq!(search["place"], real::GUILD, "a server to the search is the bare guild");
        assert!(search["query"].as_str().unwrap().starts_with(&format!("from:{} ", real::BOB)) || search["query"] == format!("from:{}", real::BOB), "{search}");
    }
    let shown = words(&fake.slots["aside"]);
    assert!(shown.contains("Bob") && shown.contains("Mods"), "{shown}");
    assert!(shown.contains('3'), "the counts the search answered: {shown}");
    assert!(!shown.contains("isn't a Discord"), "{shown}");
}

#[test]
fn copy_id_and_mention_are_snowflakes() {
    let mut fake = fake(false);
    fake.click("menu.user", "open", &real::menu_person(real::BOB));
    fake.click("aside", "copy_id", real::BOB);
    assert_eq!(fake.last("clipboard.write")["text"], real::BOB);
    fake.click("aside", "copy_mention", real::BOB);
    assert_eq!(fake.last("clipboard.write")["text"], format!("<@{}>", real::BOB));
}
