//! Unsuppress Embeds: the menu rows call messages.suppress_embeds with the open room.
use ports_harness::{real, Fake};
use serde_json::{json, Value};

const ROOM: (&str, &str) = ("7000", "7001");

fn start() -> ports_harness::Fake {
    Fake::new("unsuppress-embeds").later_true(&["messages.suppress_embeds"]).start()
}

fn calls(fake: &Fake) -> Vec<Value> {
    fake.called_with("messages.suppress_embeds")
}

#[test]
fn starts_with_no_settings() {
    let fake = start();
    fake.assert_clean();
}

#[test]
fn unsuppress_row_clears_the_flag_in_the_open_room() {
    let mut fake = start();
    let room = real::room(ROOM.0, ROOM.1);
    fake.menu_with("unsuppress", &real::menu_message("123"), Some(&room), None);
    let c = calls(&fake);
    assert_eq!(c.len(), 1, "{c:?}");
    assert_eq!(c[0]["room"], json!(room));
    assert_eq!(c[0]["message"], json!("d:123"));
    assert_eq!(c[0]["suppress"], json!(false));
    assert!(fake.toasts.iter().any(|t| t == "Embeds shown again"), "{:?}", fake.toasts);
    fake.assert_clean();
}

#[test]
fn suppress_row_sets_the_flag() {
    let mut fake = start();
    let room = real::dm_room("55");
    fake.menu_with("suppress", &real::menu_message("9"), Some(&room), None);
    let c = calls(&fake);
    assert_eq!(c.len(), 1);
    assert_eq!(c[0]["suppress"], json!(true));
    assert!(fake.toasts.iter().any(|t| t == "Embeds hidden"));
    fake.assert_clean();
}

#[test]
fn say_done_off_keeps_quiet() {
    let mut fake = Fake::new("unsuppress-embeds").setting("say_done", json!(false)).later_true(&["messages.suppress_embeds"]).start();
    fake.menu_with("unsuppress", &real::menu_message("1"), Some(&real::room("1", "2")), None);
    assert_eq!(calls(&fake).len(), 1);
    assert!(fake.toasts.is_empty(), "{:?}", fake.toasts);
    fake.assert_clean();
}

#[test]
fn a_refusal_is_said() {
    let mut fake = Fake::new("unsuppress-embeds").answer("messages.suppress_embeds", |_| json!({ "error": { "message": "Missing Permissions" } })).start();
    fake.menu_with("suppress", &real::menu_message("1"), Some(&real::room("1", "2")), None);
    assert!(fake.toasts.iter().any(|t| t.contains("Couldn't hide the embeds")), "{:?}", fake.toasts);
    fake.assert_clean();
}

#[test]
fn no_room_is_said_and_nothing_is_sent() {
    let mut fake = start();
    fake.menu("unsuppress", &real::menu_message("1"));
    assert!(calls(&fake).is_empty());
    assert_eq!(fake.toasts.len(), 1);
    fake.assert_clean();
}

#[test]
fn rows_follow_the_settings_and_who_may() {
    let m: Value = serde_json::from_str(include_str!("../../plugins/unsuppress-embeds/yapfast-plugin.json")).unwrap();
    let rows = m["menus"].as_array().unwrap();
    assert_eq!(rows.len(), 4);
    for r in rows {
        let who = &r["when"];
        assert!(who["own"] == json!(true) || who["permission"] == json!("manage_messages"));
        assert!(who["setting"]["setting"].as_str().map_or(false, |k| k.starts_with("show_")));
    }
}
