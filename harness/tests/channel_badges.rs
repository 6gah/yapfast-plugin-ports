//! channel-badges in the helper: the open server's channels get badges (NSFW, the rules channel, a room's kind), the
//! switches, labels, colours and the one-badge choice change them, and a channel that lost its badges loses its mark.
use ports_harness::{Fake, ok};
use serde_json::{Value, json};

const SERVER: &str = "1500000000000000100";
const GENERAL: &str = "discord:1500000000000000100:1500000000000000011";
const RULES: &str = "discord:1500000000000000100:1500000000000000012";
const LOUNGE: &str = "discord:1500000000000000100:1500000000000000013";
const SPICY: &str = "discord:1500000000000000100:1500000000000000014";
const OTHER: &str = "discord:1500000000000000200:1500000000000000021";

fn build() -> ports_harness::Builder {
    Fake::new("channel-badges")
        .answer("rooms.selected", |_| ok(json!({ "id": "discord:1500000000000000100:1500000000000000011", "name": "general", "server": "1500000000000000100" })))
        .answer("rooms.list", |_| ok(json!([
            { "id": "discord:1500000000000000100:1500000000000000011", "name": "general", "server": "1500000000000000100", "kind": "text" },
            { "id": "discord:1500000000000000100:1500000000000000012", "name": "rules", "server": "1500000000000000100", "kind": "text" },
            { "id": "discord:1500000000000000100:1500000000000000013", "name": "Lounge", "server": "1500000000000000100", "voice": [{ "id": "1", "name": "A" }] },
            { "id": "discord:1500000000000000100:1500000000000000014", "name": "spicy", "server": "1500000000000000100", "nsfw": true, "kind": "text" },
            { "id": "discord:1500000000000000200:1500000000000000021", "name": "elsewhere", "server": "1500000000000000200", "kind": "text" },
            { "id": "discord:@me:5", "name": "Ada", "dm": true },
        ])))
        .server_details(json!({ "rules_channel": "1500000000000000012", "created_ms": 1u64, "boosts": 0, "boost_tier": 0,
            "text_channels": 1, "voice_channels": 1, "categories": 1, "role_count": 1 }))
}

/// The last mark each room got.
fn marks(fake: &Fake) -> std::collections::BTreeMap<String, Value> {
    let mut out = std::collections::BTreeMap::new();
    for mark in fake.called_with("ui.mark_row") {
        out.insert(mark["room"].as_str().unwrap().to_owned(), mark);
    }
    out
}

fn words(mark: &Value) -> Vec<String> {
    mark["badges"].as_array().map(|list| list.iter().map(|b| b["text"].as_str().unwrap_or_default().to_owned()).collect()).unwrap_or_default()
}

#[test]
fn the_open_servers_channels_wear_their_badges() {
    let mut fake = build().start();
    fake.settle();
    let marks = marks(&fake);
    assert_eq!(words(&marks[GENERAL]), ["Text"]);
    assert_eq!(words(&marks[RULES]), ["Rules", "Text"]);
    assert_eq!(words(&marks[LOUNGE]), ["Voice"], "someone is in it");
    assert_eq!(words(&marks[SPICY]), ["NSFW", "Text"]);
    assert!(marks[SPICY]["badges"].to_string().contains("#e91e63"), "the original's NSFW colour to start with: {}", marks[SPICY]);
    assert!(!marks.contains_key(OTHER), "another server's channel is not marked");
    assert!(marks.keys().all(|room| !room.contains("@me")), "no DM");
    assert!(marks[SPICY]["tooltip"].as_str().unwrap().contains("This channel is marked as NSFW."), "{}", marks[SPICY]);
    assert_eq!(fake.last("servers.details")["server"], SERVER, "asked by the bare id");
    fake.assert_clean();
}

#[test]
fn a_channel_with_no_known_type_gets_no_type_badge() {
    let fake = Fake::new("channel-badges")
        .answer("rooms.selected", |_| ok(json!({ "id": "discord:1500000000000000100:1500000000000000011", "server": "1500000000000000100" })))
        .answer("rooms.list", |_| ok(json!([{ "id": "discord:1500000000000000100:1500000000000000011", "name": "general", "server": "1500000000000000100" }])))
        .start();
    assert!(marks(&fake).is_empty(), "Yapfast sends no type, so nothing is guessed: {:?}", marks(&fake));
}

#[test]
fn the_choices_change_the_badges() {
    let mut fake = build().start();
    fake.change(json!({ "one_badge": true }));
    assert_eq!(words(&marks(&fake)[SPICY]), ["NSFW"]);
    fake.change(json!({ "one_badge": false, "show_nsfw": false, "label_text": "Chat", "colour_text": "#112233", "badge_look": "tint" }));
    let shown = marks(&fake);
    assert_eq!(words(&shown[SPICY]), ["Chat"]);
    assert!(shown[SPICY]["badges"][0].to_string().contains("#112233"), "{}", shown[SPICY]);
    fake.change(json!({ "follow_theme": true }));
    assert!(!marks(&fake)[SPICY]["badges"][0].to_string().contains("#112233"), "the theme's colour");
    fake.assert_clean();
}

#[test]
fn a_badge_turned_off_everywhere_takes_the_mark_away() {
    let mut fake = build().start();
    fake.change(json!({ "show_text": false, "show_voice": false, "show_nsfw": false, "show_rules": false }));
    let cleared: Vec<String> = fake.called_with("ui.clear_rows").iter().filter_map(|c| c["room"].as_str().map(str::to_owned)).collect();
    for room in [GENERAL, RULES, LOUNGE, SPICY] {
        assert!(cleared.contains(&room.to_owned()), "{room} cleared: {cleared:?}");
    }
    fake.assert_clean();
}

#[test]
fn another_server_opening_marks_its_channels() {
    let mut fake = build().start();
    fake.event("room_selected", Some(OTHER), None, false, json!({ "id": OTHER, "name": "elsewhere", "server": "1500000000000000200" }));
    assert_eq!(words(&marks(&fake)[OTHER]), ["Text"]);
    let cleared: Vec<String> = fake.called_with("ui.clear_rows").iter().filter_map(|c| c["room"].as_str().map(str::to_owned)).collect();
    assert!(cleared.contains(&GENERAL.to_owned()), "the old server's marks go: {cleared:?}");
}
