//! Invite Defaults: the Quick Invite rows make an invite with the saved defaults.
use ports_harness::{real, Fake};
use serde_json::{json, Value};

const M: &str = "invites.create";

fn start() -> Fake {
    Fake::new("invite-defaults").new_invite("abc123").start()
}

fn calls(fake: &Fake) -> Vec<Value> {
    fake.called_with(M)
}

#[test]
fn starts_with_no_settings_and_asks_nothing() {
    let fake = start();
    assert!(calls(&fake).is_empty());
    assert!(fake.called_with("clipboard.write").is_empty());
    fake.assert_clean();
}

#[test]
fn a_channel_row_invites_with_the_defaults_of_the_original() {
    let mut fake = start();
    let room = real::room("4100", "7");
    fake.menu("quick", &room);
    let c = calls(&fake);
    assert_eq!(c.len(), 1, "{c:?}");
    assert_eq!(c[0], json!({ "room": room, "max_age": 0, "max_uses": 0, "temporary": false }));
    assert_eq!(fake.called_with("clipboard.write")[0]["text"], json!("https://discord.gg/abc123"));
    assert!(fake.toasts.iter().any(|t| t.contains("https://discord.gg/abc123")), "{:?}", fake.toasts);
    fake.assert_clean();
}

#[test]
fn every_setting_reaches_the_call() {
    let mut fake = Fake::new("invite-defaults")
        .setting("invite_duration", json!("604800"))
        .setting("max_uses", json!("25"))
        .setting("temporary_membership", json!(true))
        .new_invite("x")
        .start();
    fake.menu("quick", &real::room("1", "2"));
    let c = calls(&fake);
    assert_eq!(c[0]["max_age"], json!(604800));
    assert_eq!(c[0]["max_uses"], json!(25));
    assert_eq!(c[0]["temporary"], json!(true));
    fake.assert_clean();
}

#[test]
fn copy_link_off_keeps_the_clipboard_alone() {
    let mut fake = Fake::new("invite-defaults").setting("copy_link", json!(false)).new_invite("x").start();
    fake.menu("quick", &real::room("1", "2"));
    assert_eq!(calls(&fake).len(), 1);
    assert!(fake.called_with("clipboard.write").is_empty());
    assert!(fake.toasts.iter().any(|t| t.starts_with("Invite made")), "{:?}", fake.toasts);
    fake.assert_clean();
}

#[test]
fn say_done_off_keeps_quiet_but_still_copies() {
    let mut fake = Fake::new("invite-defaults").setting("say_done", json!(false)).new_invite("x").start();
    fake.menu("quick", &real::room("1", "2"));
    assert_eq!(fake.called_with("clipboard.write").len(), 1);
    assert!(fake.toasts.is_empty(), "{:?}", fake.toasts);
    fake.assert_clean();
}

#[test]
fn a_server_row_uses_the_open_room_of_that_server() {
    let mut fake = start();
    let open = real::room("4100", "9");
    fake.menu_with("quick", &real::menu_server("4100"), Some(&open), None);
    assert_eq!(calls(&fake)[0]["room"], json!(open));
    fake.assert_clean();
}

#[test]
fn a_server_row_elsewhere_takes_the_first_text_channel_of_the_sidebar() {
    let mut fake = Fake::new("invite-defaults")
        .new_invite("x")
        .answer("rooms.list", |_| {
            json!({ "ok": [
                { "id": "discord:4100:1", "server": "4100", "voice": true, "name": "vc" },
                { "id": "discord:5:2", "server": "5", "name": "other" },
                { "id": "discord:4100:3", "server": "4100", "name": "general" }
            ] })
        })
        .start();
    let elsewhere = real::room("5", "2");
    fake.menu_with("quick", &real::menu_server("4100"), Some(&elsewhere), None);
    assert_eq!(calls(&fake)[0]["room"], json!("discord:4100:3"));
    fake.assert_clean();
}

#[test]
fn a_server_with_no_known_channel_says_so_and_asks_nothing() {
    let mut fake = Fake::new("invite-defaults").new_invite("x").answer("rooms.list", |_| json!({ "ok": [] })).start();
    fake.menu("quick", &real::menu_server("4100"));
    assert!(calls(&fake).is_empty());
    assert!(fake.toasts.iter().any(|t| t.contains("Couldn't tell which channel")), "{:?}", fake.toasts);
    fake.assert_clean();
}

#[test]
fn a_refusal_is_said_even_when_quiet() {
    let mut fake = Fake::new("invite-defaults")
        .setting("say_done", json!(false))
        .answer(M, |_| json!({ "error": { "message": "Missing Permissions" } }))
        .start();
    fake.menu("quick", &real::room("1", "2"));
    assert!(fake.toasts.iter().any(|t| t.contains("Couldn't make the invite")), "{:?}", fake.toasts);
    assert!(fake.called_with("clipboard.write").is_empty());
    fake.assert_clean();
}

#[test]
fn a_late_answer_is_handled() {
    let mut fake = Fake::new("invite-defaults").start();
    fake.menu("quick", &real::room("1", "2"));
    if !fake.waiting(M).is_empty() {
        fake.finish(M, json!({ "ok": { "code": "late", "url": "https://discord.gg/late" } }));
        assert!(fake.toasts.iter().any(|t| t.contains("discord.gg/late")), "{:?}", fake.toasts);
    }
    fake.assert_clean();
}

#[test]
fn rows_are_on_server_header_and_channel_menus_for_those_who_may_invite() {
    let m: Value = serde_json::from_str(include_str!("../../plugins/invite-defaults/yapfast-plugin.json")).unwrap();
    let rows = m["menus"].as_array().unwrap();
    let targets: Vec<_> = rows.iter().map(|r| r["target"].as_str().unwrap()).collect();
    assert_eq!(targets, ["channel", "server", "server_header"]);
    assert!(rows.iter().all(|r| r["when"]["permission"] == "create_instant_invite" && r["action"] == "quick"));
    let caps = m["permissions"]["capabilities"].as_array().unwrap();
    for c in ["servers.manage", "servers.read", "clipboard.write"] {
        assert!(caps.contains(&json!(c)), "{c}");
    }
}

#[test]
fn a_server_row_tries_the_next_channel_when_one_refuses() {
    let mut fake = Fake::new("invite-defaults")
        .answer("rooms.list", |_| {
            json!({ "ok": [
                { "id": "discord:4100:1", "server": "4100", "name": "rules" },
                { "id": "discord:4100:2", "server": "4100", "name": "general" }
            ] })
        })
        .answer(M, |p| {
            if p["room"] == json!("discord:4100:1") {
                json!({ "error": { "message": "Missing Permissions" } })
            } else {
                json!({ "ok": { "code": "ok2", "url": "https://discord.gg/ok2" } })
            }
        })
        .start();
    let elsewhere = real::room("5", "2");
    fake.menu_with("quick", &real::menu_server("4100"), Some(&elsewhere), None);
    let rooms: Vec<_> = calls(&fake).iter().map(|c| c["room"].clone()).collect();
    assert_eq!(rooms, [json!("discord:4100:1"), json!("discord:4100:2")]);
    assert!(fake.toasts.iter().any(|t| t.contains("discord.gg/ok2")), "{:?}", fake.toasts);
    assert!(!fake.toasts.iter().any(|t| t.contains("Couldn't make")), "{:?}", fake.toasts);
    fake.assert_clean();
}

#[test]
fn a_server_row_gives_up_after_three_refusals() {
    let rooms: Vec<Value> = (1..=5).map(|n| json!({ "id": format!("discord:4100:{n}"), "server": "4100" })).collect();
    let mut fake = Fake::new("invite-defaults")
        .answer("rooms.list", move |_| json!({ "ok": rooms.clone() }))
        .answer(M, |_| json!({ "error": { "message": "Missing Permissions" } }))
        .start();
    fake.menu_with("quick", &real::menu_server("4100"), Some(&real::room("5", "2")), None);
    assert_eq!(calls(&fake).len(), 3);
    assert!(fake.toasts.iter().any(|t| t.contains("Couldn't make the invite")), "{:?}", fake.toasts);
    fake.assert_clean();
}
