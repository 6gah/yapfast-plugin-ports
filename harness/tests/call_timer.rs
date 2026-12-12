//! Call Timer in the helper: each person's time in a voice channel is a badge on
//! their own row under the channel (`ui.mark_row` with `person`), in every server
//! voice channel the sidebar lists, re-sent only when its words changed and taken
//! away when they leave. Your own row is never badged (the voice dock has your time).
use ports_harness::real;
use ports_harness::{Fake, ok};
use serde_json::{Value, json};

const T0: u64 = 1_767_225_600_000;
const LOUNGE: &str = "discord:1500000000000000100:1500000000000000009";
const GAMING: &str = "discord:1500000000000000100:1500000000000000010";
const OTHER_SERVER: &str = "discord:1500000000000000200:1500000000000000020";
const DM_CALL: &str = "discord:@me:1500000000000000030";

fn who(id: &str, own: bool) -> Value {
    json!({ "id": id, "name": format!("P{id}"), "own": own, "muted": false, "deafened": false, "server_muted": false, "speaking": false, "streaming": false, "video": false })
}

fn room(id: &str, people: Vec<Value>) -> Value {
    json!({ "id": id, "name": "Lounge", "network": "discord", "server": "1500000000000000100", "dm": false, "kind": "voice", "voice": people })
}

fn fake(rooms: Vec<Value>) -> Fake {
    Fake::new("call-timer").answer("rooms.list", move |_| ok(json!(rooms))).setting("show_without_hover", json!(true)).setting("show_seconds", json!(true)).start()
}

fn marks(fake: &Fake) -> Vec<Value> {
    fake.called_with("ui.mark_row")
}

fn text_of(mark: &Value) -> String {
    mark["badges"][0]["text"].as_str().unwrap_or_default().to_owned()
}

fn join(fake: &mut Fake, room: &str, person: &str) {
    fake.event("voice_join", Some(room), Some(person), false, json!({ "person": person, "name": "Someone", "room": room }));
}

fn leave(fake: &mut Fake, room: &str, person: &str) {
    fake.event("voice_leave", Some(room), Some(person), false, json!({ "person": person, "room": room }));
}

#[test]
fn nobody_in_a_voice_channel_marks_nothing_and_ticks_nothing() {
    let fake = fake(vec![room(LOUNGE, vec![])]);
    assert!(marks(&fake).is_empty());
    assert!(fake.called_with("timers.every").is_empty(), "no tick for nothing to time");
    assert!(!fake.slots.contains_key("account.panel"), "nothing over the account any more");
    fake.assert_clean();
}

#[test]
fn people_already_in_voice_channels_are_timed_from_the_start_and_you_are_not() {
    let mut fake = fake(vec![room(LOUNGE, vec![who("2", false), who("1", true)]), room(GAMING, vec![who("3", false)])]);
    let first = marks(&fake);
    let on: Vec<(String, String)> = first.iter().map(|m| (m["room"].as_str().unwrap().to_owned(), m["person"].as_str().unwrap().to_owned())).collect();
    assert!(on.contains(&(LOUNGE.into(), "2".into())) && on.contains(&(GAMING.into(), "3".into())), "{on:?}");
    assert!(!on.iter().any(|(_, person)| person == "1"), "your own row is the dock's: {on:?}");
    assert!(first.iter().all(|m| text_of(m) == "00:00"), "{first:?}");
    assert_eq!(fake.called_with("timers.every")[0]["interval_ms"], 1000);
    fake.clock_ms += 65_000;
    fake.tick("tick");
    let later = marks(&fake);
    assert!(later.iter().any(|m| m["person"] == "2" && text_of(m) == "01:05"), "{later:?}");
    fake.assert_clean();
}

#[test]
fn someone_joining_any_channel_gets_a_badge_and_leaving_takes_it_away() {
    let mut fake = fake(vec![]);
    fake.clock_ms = T0;
    join(&mut fake, OTHER_SERVER, "7");
    let one = marks(&fake);
    assert_eq!((one[0]["room"].as_str(), one[0]["person"].as_str()), (Some(OTHER_SERVER), Some("7")), "a channel of another server too: {one:?}");
    fake.clock_ms = T0 + 125_000;
    fake.tick("tick");
    assert_eq!(text_of(marks(&fake).last().unwrap()), "02:05", "{:?}", marks(&fake));
    leave(&mut fake, OTHER_SERVER, "7");
    let gone = marks(&fake);
    let last = gone.last().unwrap();
    assert_eq!((last["person"].as_str(), last.get("badges").is_none()), (Some("7"), true), "a mark of nothing takes it away: {last}");
    let calls = marks(&fake).len();
    fake.clock_ms += 5_000;
    fake.tick("tick");
    assert_eq!(marks(&fake).len(), calls, "no one left to time");
    assert!(!fake.called_with("timers.cancel").is_empty(), "no tick runs for an empty list");
    fake.assert_clean();
}

#[test]
fn moving_channels_starts_the_time_again_in_the_new_one() {
    let mut fake = fake(vec![]);
    fake.clock_ms = T0;
    join(&mut fake, LOUNGE, "2");
    fake.clock_ms = T0 + 60_000;
    fake.tick("tick");
    leave(&mut fake, LOUNGE, "2");
    join(&mut fake, GAMING, "2");
    let moved = marks(&fake);
    let last = moved.last().unwrap();
    assert_eq!((last["room"].as_str(), text_of(last).as_str()), (Some(GAMING), "00:00"), "{moved:?}");
    fake.assert_clean();
}

#[test]
fn dm_calls_and_your_own_comings_and_goings_are_not_timed() {
    let mut fake = fake(vec![]);
    join(&mut fake, DM_CALL, "2");
    fake.event("voice_join", Some(LOUNGE), Some("1"), true, json!({ "person": "1", "name": "Me", "room": LOUNGE }));
    assert!(marks(&fake).is_empty(), "the original times server voice channels, and your row is the dock's: {:?}", marks(&fake));
    fake.assert_clean();
}

#[test]
fn only_rows_whose_words_changed_are_marked_again() {
    // Without seconds a time changes once a minute: a tick in between sends nothing.
    let mut fake = Fake::new("call-timer").answer("rooms.list", |_| ok(json!([room(LOUNGE, vec![who("2", false), who("3", false)])]))).setting("show_without_hover", json!(true)).start();
    assert_eq!(fake.called_with("timers.every")[0]["interval_ms"], 5000, "no second to show, so no tick each second");
    let start = marks(&fake).len();
    assert_eq!(start, 2);
    fake.clock_ms += 20_000;
    fake.tick("tick");
    assert_eq!(marks(&fake).len(), start, "00:00 is still 00:00");
    fake.clock_ms += 45_000;
    fake.tick("tick");
    assert_eq!(marks(&fake).len(), start + 2, "a minute passed for both");
    assert!(marks(&fake).iter().skip(start).all(|m| text_of(m) == "00:01"));
    fake.assert_clean();
}

#[test]
fn the_settings_change_every_badge() {
    let mut fake = fake(vec![room(LOUNGE, vec![who("2", false)])]);
    fake.clock_ms += 5 * 60_000 + 3_000;
    fake.tick("tick");
    assert_eq!(text_of(marks(&fake).last().unwrap()), "05:03");
    fake.change(json!({ "format": "human" }));
    assert_eq!(text_of(marks(&fake).last().unwrap()), "5m 3s", "{:?}", marks(&fake).last());

    // Off: a clock on the row and the time on hover.
    fake.change(json!({ "show_without_hover": false }));
    let badge = marks(&fake).last().unwrap()["badges"][0].clone();
    assert_eq!((badge["icon"].as_str(), badge["tooltip"].as_str(), badge["text"].as_str().unwrap_or_default()), (Some("clock"), Some("5m 3s"), ""), "{badge}");

    fake.change(json!({ "show_without_hover": true, "show_seconds": false, "format": "stopwatch" }));
    assert_eq!(text_of(marks(&fake).last().unwrap()), "00:05", "to the minute");
    assert_eq!(fake.called_with("timers.every").last().unwrap()["interval_ms"], 5000);
    fake.assert_clean();
}

#[test]
fn a_long_busy_list_is_marked_in_turns_under_yapfasts_call_limit() {
    let people: Vec<Value> = (0..1500).map(|n| who(&format!("{}", 1000 + n), false)).collect();
    let mut fake = fake(vec![room(LOUNGE, people)]);
        let before = marks(&fake).len();
    assert!(before <= 500, "{before} marks at the start, Yapfast takes 1024 calls a second");
    fake.clock_ms += 1_000;
    fake.tick("tick");
    let sent = marks(&fake).len() - before;
    assert!(sent <= 500, "{sent} marks in one tick, Yapfast takes 1024 calls a second");
    fake.clock_ms += 0;
    fake.tick("tick");
    assert!(marks(&fake).len() - before > sent, "the rest follow on the next tick");
    fake.assert_clean();
}

#[test]
fn the_settings_are_only_the_peoples_times() {
    let fake = Fake::new("call-timer").answer("rooms.list", |_| ok(json!([]))).start();
    let mut keys: Vec<&str> = fake.manifest["settings"].as_array().unwrap().iter().map(|s| s["key"].as_str().unwrap()).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["format", "show_seconds", "show_without_hover"], "no own-time settings: the voice dock has that");
}

#[test]
fn the_page_groups_every_setting_once() {
    let mut fake = Fake::new("call-timer").answer("rooms.list", |_| ok(json!([]))).start();
    fake.input(json!({ "kind": "widget", "slot": "settings.page", "id": "#opened", "value": "", "subject": "" }));
    let page = &fake.slots["settings.page"];
    let mut keys: Vec<String> = fake.manifest["settings"].as_array().unwrap().iter().map(|s| s["key"].as_str().unwrap().to_owned()).collect();
    let (mut drawn, mut captions) = (Vec::new(), Vec::new());
    for row in page["rows"].as_array().unwrap() {
        for cell in row["cells"].as_array().unwrap() {
            match cell["kind"].as_str() {
                Some("caption") => captions.push(cell["text"].as_str().unwrap().to_owned()),
                Some("settings_form") => drawn.extend(cell["options"].as_array().unwrap().iter().map(|k| k.as_str().unwrap().to_owned())),
                _ => {}
            }
        }
    }
    drawn.sort();
    keys.sort();
    assert_eq!(drawn, keys, "each setting drawn once");
    assert_eq!(captions, ["Format", "Everyone in a voice channel"]);
    fake.assert_clean();
}

#[test]
fn real_ids_the_room_and_person_go_to_the_row_as_the_sidebar_names_them() {
    let room_id = real::room(real::GUILD, real::CHANNEL);
    let mut fake = fake(vec![]);
    fake.event("voice_join", Some(&room_id), Some(real::ALICE), false, json!({ "person": real::ALICE, "name": "Alice", "room": room_id }));
    let mark = marks(&fake).pop().unwrap();
    assert_eq!((mark["room"].as_str(), mark["person"].as_str()), (Some(room_id.as_str()), Some(real::ALICE)), "{mark}");
    assert!(!mark.to_string().contains("discord:") || mark["room"].as_str().unwrap().starts_with("discord:"), "{mark}");
    fake.assert_clean();
}
