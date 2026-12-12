//! streaming-channels in the helper: a channel or category marked from its menu hides (row and messages) only while
//! the trigger holds; the settings change what hides; Unmark on the page takes a mark back.
use ports_harness::{Fake, ok};
use serde_json::{Value, json};

const SERVER: &str = "discord:1400000000000000001";
const ROOM: &str = "discord:1400000000000000001:1400000000000000002";
const OTHER: &str = "discord:1400000000000000001:1400000000000000003";
const CATEGORY: &str = "discord:1400000000000000001:1400000000000000009";

fn start(settings: &[(&str, Value)], stored: &[(&str, Value)]) -> Fake {
    let mut builder = Fake::new("streaming-channels").answer("rooms.list", |_| {
        ok(json!([
            { "room": ROOM, "name": "secret" },
            { "room": OTHER, "name": "kids", "category_id": CATEGORY, "category_name": "Private" },
        ]))
    });
    for (key, value) in settings {
        builder = builder.setting(key, value.clone());
    }
    for (key, value) in stored {
        builder = builder.stored(key, value.clone());
    }
    builder.start()
}

fn streaming(fake: &mut Fake, on: bool) {
    fake.event("voice_state", None, None, false, json!({ "streaming": on, "video": false }));
}

fn hides(fake: &mut Fake, room: &str) -> bool {
    let out = fake.decorate(room, "d:1400000000000000050", "1400000000000000009", "private words", false);
    out["hide"] == true
}

fn hidden_rows(fake: &Fake) -> Vec<String> {
    fake.called_with("ui.mark_row").into_iter().filter(|m| m["hidden"] == true).filter_map(|m| m["room"].as_str().map(str::to_owned)).collect()
}

#[test]
fn starts_quiet() {
    let fake = start(&[], &[]);
    fake.assert_clean();
}

#[test]
fn a_marked_channel_hides_only_while_streaming() {
    let mut fake = start(&[], &[("channels", json!([ROOM]))]);
    assert!(!hides(&mut fake, ROOM), "not streaming");
    streaming(&mut fake, true);
    assert!(hides(&mut fake, ROOM));
    assert!(!hides(&mut fake, OTHER), "an unmarked channel stays");
    assert_eq!(hidden_rows(&fake), vec![ROOM.to_owned()]);
    streaming(&mut fake, false);
    assert!(!hides(&mut fake, ROOM));
    assert!(!fake.called_with("ui.clear_rows").is_empty(), "the row comes back");
    fake.assert_clean();
}

#[test]
fn a_marked_category_hides_its_channels() {
    let mut fake = start(&[], &[("categories", json!([CATEGORY]))]);
    streaming(&mut fake, true);
    assert!(hides(&mut fake, OTHER) && !hides(&mut fake, ROOM));
    assert_eq!(hidden_rows(&fake), vec![OTHER.to_owned()]);
}

#[test]
fn the_menus_mark_and_unmark() {
    let mut fake = start(&[], &[]);
    fake.menu("mark_channel", ROOM);
    assert_eq!(fake.storage["channels"], json!([ROOM]));
    fake.menu("mark_category", CATEGORY);
    assert_eq!(fake.storage["categories"], json!([CATEGORY]));
    fake.menu("mark_channel", ROOM);
    assert_eq!(fake.storage["channels"], json!([]));
    fake.assert_clean();
}

#[test]
fn settings_change_what_hides() {
    let mut fake = start(&[("trigger", json!("always")), ("hide_rows", json!(false)), ("placeholder", json!(false))], &[("channels", json!([ROOM]))]);
    assert!(hidden_rows(&fake).is_empty(), "rows stay");
    let out = fake.decorate(ROOM, "d:1400000000000000050", "1400000000000000009", "x", false);
    assert_eq!(out["hide"], true);
    assert!(out.get("collapse").is_none_or(|c| c == false), "{out}");
}

#[test]
fn unmark_on_the_page_takes_the_mark_back() {
    let mut fake = start(&[], &[("channels", json!([ROOM]))]);
    fake.click("settings.page", "channel.0", "");
    assert_eq!(fake.storage["channels"], json!([]));
    let _ = SERVER;
    fake.assert_clean();
}
