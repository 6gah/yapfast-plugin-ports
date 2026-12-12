//! Read All Notifications Button, function pass: `discord.mark_read` takes a server as
//! `servers.list` hands it out (bare), and the settings pick who is marked.
use ports_harness::{Fake, ok, real};
use serde_json::{Value, json};

fn servers() -> Value {
    json!([
        { "id": real::GUILD, "name": "One", "muted": false },
        { "id": "1300000000000000077", "name": "Two", "muted": true },
        { "id": "1300000000000000088", "name": "Three", "muted": false },
    ])
}

fn rooms() -> Value {
    json!([
        real::room_view(&real::room(real::GUILD, real::CHANNEL), "general"),
        real::room_view(&real::dm_room(real::DM_CHANNEL), "Bob"),
    ])
}

fn marked(fake: &Fake) -> Vec<String> {
    fake.called_with("discord.mark_read").iter().map(|call| call["room"].as_str().unwrap().to_owned()).collect()
}

#[test]
fn servers_are_marked_by_their_bare_id() {
    let mut fake = Fake::new("read-all-notifications-button").answer("servers.list", |_| ok(servers())).start();
    fake.menu("read_all", "");
    assert_eq!(marked(&fake), ["1300000000000000001", "1300000000000000077", "1300000000000000088"]);
    assert!(fake.toasts.iter().any(|toast| toast.contains("3 servers")), "{:?}", fake.toasts);
}

#[test]
fn settings_pick_servers_and_chats() {
    let mut fake = Fake::new("read-all-notifications-button")
        .setting("muted", json!(false))
        .setting("dms", json!(true))
        .answer("servers.list", |_| ok(servers()))
        .answer("rooms.list", |_| ok(rooms()))
        .start();
    fake.menu("read_all", "");
    assert_eq!(marked(&fake), ["1300000000000000001", "1300000000000000088", "discord:@me:1300000000000000004"]);
    fake.clear();
    // The picker stores the bare guild; only-mode keeps exactly those.
    fake.change(json!({ "scope_mode": "only", "servers_only": [real::server_id("1300000000000000088")], "dms": false }));
    fake.menu("read_all", "");
    assert_eq!(marked(&fake), ["1300000000000000088"]);
    fake.clear();
    fake.change(json!({ "scope_mode": "leave_out", "servers_off": [real::server_id(real::GUILD)], "muted": true }));
    fake.menu("read_all", "");
    assert_eq!(marked(&fake), ["1300000000000000077", "1300000000000000088"]);
    fake.clear();
    fake.command("read-all", json!({ "what": "dms" }));
    assert_eq!(marked(&fake), ["discord:@me:1300000000000000004"]);
}

#[test]
fn nothing_raw_reaches_the_toast() {
    let mut fake = Fake::new("read-all-notifications-button").answer("servers.list", |_| ok(servers())).start();
    fake.menu("read_all", "");
    for toast in &fake.toasts {
        assert!(!toast.contains("discord:") && !toast.contains("<"), "{toast}");
    }
}
