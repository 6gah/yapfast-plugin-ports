//! Show Timeout Duration in the helper: a timed-out member of the open
//! member list gets a countdown after their name on their messages, when it
//! ends in the member list, and a toast from their profile's button; the
//! timer reads the list again and asks the rows on screen to count down.
use ports_harness::{Fake, ok, words};
use serde_json::json;

/// 2026-01-01 00:00 UTC, the harness's clock.
const NOW: u64 = 1_767_225_600_000;
const ADA: &str = "500000000000000005";
const BOB: &str = "600000000000000006";

fn fake() -> ports_harness::Builder {
    Fake::new("show-timeout-duration")
        .answer("rooms.selected", |_| ok(json!({ "id": "discord:1:2", "name": "general", "network": "discord", "server": "1" })))
        .answer("app.locale", |_| ok(json!({ "locale": "en-GB", "utc_offset_minutes": 0 })))
        .answer("people.members", |_| {
            ok(json!([
                { "id": ADA, "name": "ada", "roles": [], "timed_out_until": NOW + 2 * 3_600_000 + 13 * 60_000 },
                { "id": BOB, "name": "bob", "roles": [] }
            ]))
        })
}

#[test]
fn a_timeout_counts_down_where_it_shows() {
    let mut fake = fake().start();
    assert_eq!(fake.last("timers.every"), json!({ "interval_ms": 60000, "tag": "tick" }));
    let badge = fake.decorate("discord:1:2", "d:1", ADA, "hi", false);
    assert_eq!(badge, json!({ "author": [{ "text": "2h 13m timeout remaining", "tone": "accent", "colour": "#ed4245", "text_colour": "#ffffff", "tooltip": "Timed out for 2 hours 13 minutes more, until 02:13" }] }));
    assert!(fake.decorate("discord:1:2", "d:2", BOB, "hi", false).is_null(), "not timed out");
    assert_eq!(fake.member(ADA, "ada", false, &[]), json!({ "text": "until 02:13", "tone": "danger" }));
    assert!(fake.member(BOB, "bob", false, &[]).is_null());

    // Each tick reads the list again and redraws the rows while anyone is timed out.
    fake.clear();
    fake.tick("tick");
    assert_eq!(fake.called_with("people.members").len(), 1);
    assert_eq!(fake.called_with("ui.redecorate").len(), 1);
    assert!(fake.called_with("ui.redecorate_members").is_empty(), "the same people are timed out: the badges stand");

    // The time kept in the tooltip, written long; the member list's badges are asked again.
    fake.clear();
    fake.change(json!({ "style": "tooltip", "every": "15" }));
    assert_eq!(fake.last("timers.every"), json!({ "interval_ms": 15000, "tag": "tick" }));
    assert_eq!(fake.called_with("ui.redecorate_members").len(), 1);
    assert_eq!(fake.decorate("discord:1:2", "d:3", ADA, "hi", false)["author"][0]["text"], "Timed out");

    // A profile that opens gets a line when its person is timed out, for them alone.
    fake.profile_open(ADA, Some("1"));
    let line = words(fake.person_slot("profile.section", ADA).expect("a line for Ada"));
    assert!(line.contains("Timed out") && line.contains("2 hours 13 minutes more, until 02:13"), "{line}");
    assert!(fake.slots.get("profile.section").is_none(), "nothing for everyone");
    fake.input(json!({ "kind": "widget", "slot": "settings.page", "id": "#opened", "value": "", "subject": "" }));
    let captions = sections_cover_every_setting(&fake.slots["settings.page"], "show-timeout-duration");
    assert_eq!(captions, ["On messages", "Member list and profiles", "Badge and countdown"]);
    fake.keep_drawings("show-timeout-duration");
    fake.profile_open(BOB, Some("1"));
    assert!(fake.person_slot("profile.section", BOB).is_none(), "Bob isn't timed out");
    assert!(fake.calls.iter().any(|call| call.method == "ui.clear_slot" && call.payload["person"] == BOB), "his old line is taken away");
    fake.change(json!({ "profile": false }));
    fake.profile_open(ADA, Some("1"));
    assert!(fake.person_slot("profile.section", ADA).is_none(), "off: no line");
    fake.assert_clean();
}

#[test]
fn off_where_turned_off() {
    let mut fake = fake().setting("chat", json!(false)).setting("members", json!(false)).start();
    assert!(fake.decorate("discord:1:2", "d:1", ADA, "hi", false).is_null());
    assert!(fake.member(ADA, "ada", false, &[]).is_null());
    fake.assert_clean();
}

#[test]
fn the_member_list_is_asked_again_when_who_is_timed_out_changes() {
    use std::cell::Cell;
    use std::rc::Rc;
    let timed = Rc::new(Cell::new(false));
    let seen = timed.clone();
    let mut fake = Fake::new("show-timeout-duration")
        .answer("rooms.selected", |_| ok(json!({ "id": "discord:1:2", "name": "general", "network": "discord", "server": "1" })))
        .answer("app.locale", |_| ok(json!({ "locale": "en-GB", "utc_offset_minutes": 0 })))
        .answer("people.members", move |_| {
            if seen.get() {
                ok(json!([{ "id": BOB, "name": "bob", "roles": [], "timed_out_until": NOW + 3_600_000 }]))
            } else {
                ok(json!([{ "id": BOB, "name": "bob", "roles": [] }]))
            }
        })
        .start();
    assert!(fake.member(BOB, "bob", false, &[]).is_null());
    fake.clear();
    fake.tick("tick");
    assert!(fake.called_with("ui.redecorate_members").is_empty(), "nothing changed");
    timed.set(true);
    fake.tick("tick");
    assert_eq!(fake.called_with("ui.redecorate_members").len(), 1, "Bob was timed out meanwhile");
    assert_eq!(fake.member(BOB, "bob", false, &[])["text"], "until 01:00");
    fake.change(json!({ "members": false }));
    fake.clear();
    timed.set(false);
    fake.tick("tick");
    assert!(fake.called_with("ui.redecorate_members").is_empty(), "the member list is off");
    fake.assert_clean();
}

/// Every manifest setting is drawn once, in a section's form under a caption,
/// and the page has no catch-all form.
fn sections_cover_every_setting(page: &serde_json::Value, port: &str) -> Vec<String> {
    let manifest: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(ports_harness::folder(port).join("yapfast-plugin.json")).unwrap()).unwrap();
    let mut keys: Vec<String> = manifest["settings"].as_array().unwrap().iter().map(|s| s["key"].as_str().unwrap().to_owned()).collect();
    let mut drawn = Vec::new();
    let mut captions = Vec::new();
    for row in page["rows"].as_array().unwrap() {
        for cell in row["cells"].as_array().unwrap() {
            match cell["kind"].as_str() {
                Some("caption") => captions.push(cell["text"].as_str().unwrap().to_owned()),
                Some("settings_form") => {
                    let options = cell["options"].as_array().unwrap();
                    assert!(!options.is_empty(), "a form of every setting: {cell}");
                    drawn.extend(options.iter().map(|key| key.as_str().unwrap().to_owned()));
                }
                _ => {}
            }
        }
    }
    let mut sorted = drawn.clone();
    sorted.sort();
    keys.sort();
    assert_eq!(sorted, keys, "each setting drawn once");
    captions
}
