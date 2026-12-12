//! Jump To in the helper: the header button, the channel, DM and message menu rows and the keybinds ask Discord for
//! the first (`after: "0"`), last or a person's first and last message and then show it (`messages.jump_to`).
use ports_harness::real::{ALICE, CHANNEL, DM_CHANNEL, GUILD};
use ports_harness::{Fake, ok};
use serde_json::json;

fn server() -> String {
    format!("discord:{GUILD}:{CHANNEL}")
}

fn dm() -> String {
    format!("discord:@me:{DM_CHANNEL}")
}

fn builder() -> ports_harness::Builder {
    Fake::new("jump-to").answer("messages.history", |payload| {
        if payload["after"] == json!("0") {
            ok(json!([{ "id": "d:100" }]))
        } else {
            ok(json!([{ "id": "d:9000" }]))
        }
    })
}

#[test]
fn starts_clean() {
    let fake = builder().start();
    fake.assert_clean();
}

#[test]
fn the_first_message_is_asked_from_zero_and_shown() {
    let mut fake = builder().start();
    fake.menu_with("first", &server(), Some(&server()), None);
    let asked = fake.last("messages.history");
    assert_eq!(asked["after"], json!("0"));
    assert_eq!(asked["limit"], json!(1));
    assert_eq!(asked["room"], json!(server()));
    assert_eq!(fake.last("messages.jump_to"), json!({ "room": server(), "message": "d:100" }));
    fake.assert_clean();
}

#[test]
fn the_last_message_is_the_newest_page_end() {
    let mut fake = builder().start();
    fake.menu_with("last", &server(), Some(&server()), None);
    assert!(fake.last("messages.history").get("after").is_none_or(|after| after.is_null()));
    assert_eq!(fake.last("messages.jump_to"), json!({ "room": server(), "message": "d:9000" }));
    fake.assert_clean();
}

#[test]
fn a_dm_persons_menu_jumps_in_the_open_conversation() {
    let mut fake = builder().start();
    fake.menu_with("first", ALICE, Some(&dm()), None);
    assert_eq!(fake.last("messages.jump_to"), json!({ "room": dm(), "message": "d:100" }));
    fake.assert_clean();
}

#[test]
fn the_keybind_and_header_button_jump_in_the_open_room() {
    let mut fake = builder().start();
    fake.menu_with("first", "", Some(&server()), None);
    assert_eq!(fake.last("messages.jump_to")["message"], json!("d:100"));
    fake.assert_clean();
}

#[test]
fn an_empty_conversation_says_so_and_jumps_nowhere() {
    let mut fake = Fake::new("jump-to").answer("messages.history", |_| ok(json!([]))).start();
    fake.menu_with("first", &server(), Some(&server()), None);
    assert!(!fake.methods().contains(&"messages.jump_to".to_owned()));
    assert!(fake.called_with("ui.toast").iter().any(|toast| toast.to_string().contains("no messages")), "{:?}", fake.methods());
    fake.keep_drawings("jump-to");
    fake.assert_clean();
}

#[test]
fn a_persons_last_message_is_the_newest_search_hit() {
    let mut fake = Fake::new("jump-to")
        .answer("messages.get", |_| ok(json!({ "id": "d:55", "author": { "id": format!("discord:{ALICE}") } })))
        .answer("messages.search", |_| ok(json!({ "total": 3, "hits": [{ "message": "d:90" }, { "message": "d:50" }, { "message": "d:20" }], "indexing": false })))
        .start();
    fake.menu_with("last-user", "d:55", Some(&server()), None);
    let asked = fake.last("messages.search");
    assert_eq!(asked["query"], json!(format!("from:{ALICE}")));
    assert_eq!(asked["place"], json!(server()));
    assert_eq!(fake.last("messages.jump_to"), json!({ "room": server(), "message": "d:90" }));
    fake.assert_clean();
}

#[test]
fn a_persons_first_message_is_the_oldest_hit_of_all_of_them() {
    let mut fake = Fake::new("jump-to")
        .answer("messages.get", |_| ok(json!({ "id": "d:55", "author": { "id": ALICE } })))
        .answer("messages.search", |payload| {
            if payload["offset"] == json!(3) {
                ok(json!({ "total": 4, "hits": [{ "message": "d:7" }], "indexing": false }))
            } else {
                ok(json!({ "total": 4, "hits": [{ "message": "d:90" }, { "message": "d:50" }], "indexing": false }))
            }
        })
        .start();
    fake.menu_with("first-user", "d:55", Some(&server()), None);
    assert_eq!(fake.called_with("messages.search").len(), 2);
    assert_eq!(fake.last("messages.jump_to"), json!({ "room": server(), "message": "d:7" }));
    fake.assert_clean();
}

#[test]
fn nobody_found_says_so() {
    let mut fake = Fake::new("jump-to")
        .answer("messages.get", |_| ok(json!({ "id": "d:55", "author": { "id": ALICE } })))
        .answer("messages.search", |_| ok(json!({ "total": 0, "hits": [], "indexing": false })))
        .start();
    fake.menu_with("last-user", "d:55", Some(&server()), None);
    assert!(!fake.methods().contains(&"messages.jump_to".to_owned()));
    fake.keep_drawings("jump-to");
    fake.assert_clean();
}
