//! sidebar-chat in the helper: Open Sidebar Chat from a room's or a person's menu, Open Previous Chat, the kept room on start.
use ports_harness::{Fake, ok};
use serde_json::{Value, json};

const A: &str = "discord:1:2";
const B: &str = "discord:1:3";
const C: &str = "discord:4:5";
const DM: &str = "discord:@me:77";

fn build() -> ports_harness::Builder {
    Fake::new("sidebar-chat")
        .answer("account.me", |_| ok(json!({ "id": "1400000000000000001", "name": "Me" })))
        .answer("people.get", |_| ok(json!({ "id": "1400000000000000050", "name": "ada", "display_name": "Ada" })))
        .answer("rooms.list", |_| ok(json!([
            { "id": "discord:@me:9", "name": "Study group", "dm": true, "group": true },
            { "id": "discord:@me:77", "name": "Ada", "dm": true },
        ])))
}

fn started() -> Fake {
    let mut fake = build().start();
    fake.select_room(A);
    fake
}

fn stored(fake: &Fake, key: &str) -> Value {
    fake.storage.get(key).cloned().unwrap_or(Value::Null)
}

#[test]
fn the_menus_name_their_rows() {
    let fake = build().start();
    let menus = fake.manifest["menus"].as_array().unwrap();
    let targets: Vec<_> = menus.iter().map(|m| m["target"].as_str().unwrap()).collect();
    assert_eq!(targets, ["channel", "thread", "group_dm", "user"]);
    assert!(menus.iter().all(|m| m["label"] == "Open Sidebar Chat"));
    assert!(fake.calls.iter().all(|c| c.method != "ui.open_beside"), "nothing opens by itself");
    fake.assert_clean();
}

#[test]
fn a_rooms_menu_opens_it_beside() {
    let mut fake = started();
    fake.menu("open", B);
    assert_eq!(fake.api.beside.as_deref(), Some(B));
    fake.assert_clean();
}

#[test]
fn a_persons_menu_opens_their_direct_message() {
    let mut fake = started();
    fake.menu("user", "1400000000000000050");
    assert_eq!(fake.api.beside.as_deref(), Some(DM));
    assert_eq!(fake.last("people.get")["person"], "1400000000000000050");
    fake.assert_clean();
}

#[test]
fn the_open_room_cannot_sit_beside_itself_and_says_so() {
    let mut fake = started();
    fake.menu("open", A);
    assert!(fake.api.beside.is_none());
    assert!(!fake.called_with("ui.toast").is_empty(), "{:?}", fake.methods());
    fake.clear();
    fake.change(json!({ "say_refusals": false }));
    fake.menu("open", A);
    assert!(fake.called_with("ui.toast").is_empty());
    fake.assert_clean();
}

#[test]
fn open_previous_steps_back_to_the_last_sidebar_chat() {
    let mut fake = started();
    for room in [B, C] {
        fake.menu("open", room);
        fake.event("beside_change", None, None, false, json!({ "room": room, "split": true, "open": A }));
    }
    assert_eq!(stored(&fake, "history"), json!([B, C]));
    fake.input(json!({ "kind": "keybind", "action": "previous" }));
    assert_eq!(fake.api.beside.as_deref(), Some(B));
    fake.input(json!({ "kind": "keybind", "action": "close" }));
    assert!(fake.api.beside.is_none());
    fake.assert_clean();
}

#[test]
fn the_sidebar_comes_back_on_the_next_start() {
    let mut fake = started();
    fake.event("beside_change", None, None, false, json!({ "room": B, "split": true, "open": A }));
    assert_eq!(stored(&fake, "kept"), json!(B));
    let mut next = build().stored("kept", json!(B)).start();
    next.select_room(A);
    assert_eq!(next.api.beside.as_deref(), Some(B), "reopened once");
    let off = build().stored("kept", json!(B)).setting("persist_sidebar", json!(false)).start();
    assert!(off.api.beside.is_none());
}
