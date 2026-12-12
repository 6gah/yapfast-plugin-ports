//! Pause Invites Forever: the server menu rows call servers.set_invites_disabled.
use ports_harness::{real, Fake};
use serde_json::{json, Value};

const M: &str = "servers.set_invites_disabled";

fn start() -> Fake {
    Fake::new("pause-invites-forever").later_true(&[M]).start()
}

fn calls(fake: &Fake) -> Vec<Value> {
    fake.called_with(M)
}

#[test]
fn starts_with_no_settings_and_asks_nothing() {
    let fake = start();
    assert!(calls(&fake).is_empty());
    fake.assert_clean();
}

#[test]
fn pause_row_pauses_with_no_end() {
    let mut fake = start();
    fake.menu("pause", &real::menu_server("4100"));
    let c = calls(&fake);
    assert_eq!(c.len(), 1, "{c:?}");
    assert_eq!(c[0]["server"], json!("4100"));
    assert_eq!(c[0]["disabled"], json!(true));
    assert!(fake.toasts.iter().any(|t| t == "Invites paused with no end"), "{:?}", fake.toasts);
    fake.assert_clean();
}

#[test]
fn resume_row_lets_invites_in_again() {
    let mut fake = start();
    fake.menu("resume", &real::menu_server("4100"));
    let c = calls(&fake);
    assert_eq!(c.len(), 1);
    assert_eq!(c[0]["disabled"], json!(false));
    assert!(fake.toasts.iter().any(|t| t == "Invites let in again"), "{:?}", fake.toasts);
    fake.assert_clean();
}

#[test]
fn a_network_prefixed_target_is_read() {
    let mut fake = start();
    fake.menu("pause", "discord:4100");
    assert_eq!(calls(&fake)[0]["server"], json!("4100"));
}

#[test]
fn say_done_off_keeps_quiet() {
    let mut fake = Fake::new("pause-invites-forever").setting("say_done", json!(false)).later_true(&[M]).start();
    fake.menu("pause", &real::menu_server("1"));
    assert_eq!(calls(&fake).len(), 1);
    assert!(fake.toasts.is_empty(), "{:?}", fake.toasts);
    fake.assert_clean();
}

#[test]
fn a_refusal_is_said_even_when_quiet() {
    let mut fake = Fake::new("pause-invites-forever")
        .setting("say_done", json!(false))
        .answer(M, |_| json!({ "error": { "message": "Missing Permissions" } }))
        .start();
    fake.menu("pause", &real::menu_server("1"));
    assert!(fake.toasts.iter().any(|t| t.contains("Couldn't pause the invites")), "{:?}", fake.toasts);
    fake.assert_clean();
}

#[test]
fn a_late_answer_is_handled() {
    let mut fake = Fake::new("pause-invites-forever").start();
    fake.menu("resume", &real::menu_server("1"));
    if !fake.waiting(M).is_empty() {
        fake.finish(M, json!({ "ok": true }));
    }
    fake.assert_clean();
}

#[test]
fn rows_are_for_those_who_may_manage_the_server() {
    let m: Value = serde_json::from_str(include_str!("../../plugins/pause-invites-forever/yapfast-plugin.json")).unwrap();
    let rows = m["menus"].as_array().unwrap();
    assert_eq!(rows.len(), 4);
    for r in rows {
        assert_eq!(r["when"]["permission"], json!("manage_guild"));
        assert!(r["target"] == "server" || r["target"] == "server_header");
    }
    let resume: Vec<_> = rows.iter().filter(|r| r["action"] == "resume").collect();
    assert_eq!(resume.len(), 2);
    assert!(resume.iter().all(|r| r["when"].get("setting").is_none()), "Resume must always show");
    assert!(m["settings"].as_array().unwrap().iter().all(|s| s["key"] != "show_resume"));
    assert!(m["permissions"]["capabilities"].as_array().unwrap().contains(&json!("servers.manage")));
}
