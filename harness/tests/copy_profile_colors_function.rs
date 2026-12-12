//! Copy Profile Colors with real shapes: the person menu hands a BARE snowflake, the
//! server profile asks with the BARE guild, and the open room is learned even when the
//! plugin was never told `room_selected` (it was woken by the menu).
use ports_harness::{Fake, ok, pending, real};
use serde_json::json;

fn profile() -> serde_json::Value {
    ok(json!({ "id": real::ALICE, "name": "Alice", "username": "alice", "created_ms": 1, "theme_colours": [1052945, 6631526] }))
}

fn open_room_answer() -> serde_json::Value {
    ok(real::room_view(&real::room(real::GUILD, real::CHANNEL), "general"))
}

#[test]
fn main_and_server_rows_ask_with_bare_ids_and_copy_plain_hex() {
    let mut fake = Fake::new("copy-profile-colors").answer("people.profile", |_| pending("profile")).start();
    fake.event("room_selected", Some(&real::room(real::GUILD, real::CHANNEL)), None, true, real::room_view(&real::room(real::GUILD, real::CHANNEL), "general"));
    fake.menu("main", &real::menu_person(real::ALICE));
    assert_eq!(fake.waiting("people.profile"), vec![json!({ "person": real::ALICE })]);
    fake.finish("people.profile", profile());
    let copied = fake.last("clipboard.write")["text"].as_str().unwrap().to_owned();
    assert_eq!(copied, "Primary-color #101111, Secondary-Color #653066");
    assert!(!copied.contains("discord:") && !copied.contains(real::ALICE));
    // Server profile: the guild is the BARE one.
    fake.menu("server", &real::menu_person(real::ALICE));
    assert_eq!(fake.waiting("people.profile"), vec![json!({ "person": real::ALICE, "server": real::GUILD })]);
    fake.finish("people.profile", profile());
    // In a DM the server row falls back to the main profile and says so.
    fake.event("room_selected", Some(&real::dm_room(real::DM_CHANNEL)), None, true, real::room_view(&real::dm_room(real::DM_CHANNEL), "Alice"));
    fake.menu("server", &real::menu_person(real::ALICE));
    assert_eq!(fake.waiting("people.profile"), vec![json!({ "person": real::ALICE })]);
    assert!(fake.toasts.iter().any(|t| t.contains("This is a DM")), "{:?}", fake.toasts);
}

/// The plugin is woken by the menu with the room already open: no `room_selected` was seen.
#[test]
fn the_server_row_finds_the_open_room_itself() {
    let mut fake = Fake::new("copy-profile-colors")
        .answer("people.profile", |_| pending("profile"))
        .answer("rooms.selected", |_| open_room_answer())
        .start();
    fake.menu("server", &real::menu_person(real::ALICE));
    assert_eq!(fake.waiting("people.profile"), vec![json!({ "person": real::ALICE, "server": real::GUILD })]);
    assert!(!fake.toasts.iter().any(|t| t.contains("This is a DM")), "{:?}", fake.toasts);
}

#[test]
fn format_and_case_settings_change_the_text() {
    let mut fake = Fake::new("copy-profile-colors").answer("people.profile", |_| pending("profile")).setting("format", json!("rgb")).setting("upper", json!(true)).start();
    fake.menu("main", real::ALICE);
    fake.finish("people.profile", profile());
    assert_eq!(fake.last("clipboard.write")["text"], "rgb(16, 17, 17), rgb(101, 48, 102)");
    fake.change(json!({ "format": "hex", "upper": true }));
    fake.menu("main", real::ALICE);
    fake.finish("people.profile", profile());
    assert_eq!(fake.last("clipboard.write")["text"], "#101111, #653066");
    fake.change(json!({ "toast": false }));
    fake.toasts.clear();
    fake.menu("main", real::ALICE);
    fake.finish("people.profile", profile());
    assert!(fake.toasts.is_empty());
}
