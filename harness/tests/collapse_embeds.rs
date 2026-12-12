//! Collapse Embeds in the helper: a message with embeds or files gets a
//! button, folding hides them, the state is kept, the settings change it.
use ports_harness::{Fake, ok, words};
use serde_json::{Value, json};

const ROOM: &str = "discord:111111111111111111:222222222222222222";
const ID: &str = "d:333333333333333333";
const DIGITS: &str = "333333333333333333";

fn message(id: &str, embeds: Value, files: Value, flags: u64) -> Value {
    json!({ "id": id, "room": ROOM, "body": "look", "at": 1_764_352_920_000_i64, "author": { "id": "5", "name": "cy" },
        "embeds": embeds, "attachments": files, "flags": flags })
}

fn embeds() -> Value {
    json!([{ "url": "https://example.com/a", "title": "A page", "provider": "Example" }])
}

fn files() -> Value {
    json!([{ "id": "1", "name": "notes.txt", "bytes": 12, "media": "discord://1" }, { "id": "2", "name": "log.txt", "bytes": 3, "media": "discord://2" }])
}

fn arrive(fake: &mut Fake, message: Value) {
    fake.event("message_create", Some(ROOM), Some("5"), false, message);
}

fn row(decoration: &Value) -> String {
    words(&decoration["tree"])
}

#[test]
fn an_embed_and_its_files_fold_and_open() {
    let mut fake = Fake::new("collapse-embeds").start();
    arrive(&mut fake, message(ID, embeds(), files(), 0));
    let open = fake.decorate(ROOM, ID, "5", "look", false);
    assert!(open.get("hide_embeds").is_none() && open.get("hide_media").is_none(), "{open}");
    let cells = open["tree"]["rows"][0]["cells"].as_array().expect("one row");
    assert_eq!(cells.len(), 2, "one control per kind, nothing else while open: {open}");
    assert_eq!((cells[0]["icon"].as_str(), cells[1]["icon"].as_str()), (Some("eye-off"), Some("eye-off")));
    fake.click("message", "embeds", ID);
    let folded = fake.decorate(ROOM, ID, "5", "look", false);
    assert_eq!(folded["hide_embeds"], true, "{folded}");
    assert!(folded.get("hide_media").is_none());
    assert!(row(&folded).contains("Example"), "{}", row(&folded));
    assert_eq!(fake.storage["states"][format!("e:{DIGITS}")]["shown"], false);
    fake.click("message", "files", ID);
    let both = fake.decorate(ROOM, ID, "5", "look", false);
    assert_eq!((both["hide_embeds"].clone(), both["hide_media"].clone()), (json!(true), json!(true)));
    assert!(row(&both).contains("notes.txt, log.txt"), "{}", row(&both));
    fake.click("message", "embeds", ID);
    fake.click("message", "files", ID);
    let open = fake.decorate(ROOM, ID, "5", "look", false);
    assert!(open.get("hide_embeds").is_none() && open.get("hide_media").is_none());
    assert!(fake.methods().contains(&"ui.redecorate".to_owned()));
    fake.keep_drawings("collapse-embeds");
    fake.assert_clean();
}

#[test]
fn a_plain_message_gets_nothing_and_a_suppressed_embed_no_button() {
    let mut fake = Fake::new("collapse-embeds").start();
    arrive(&mut fake, message("d:444444444444444444", json!([]), json!([]), 0));
    assert!(fake.decorate(ROOM, "d:444444444444444444", "5", "hi", false).get("tree").is_none());
    arrive(&mut fake, message("d:555555555555555555", embeds(), json!([]), 4));
    assert!(fake.decorate(ROOM, "d:555555555555555555", "5", "hi", false).get("tree").is_none());
    fake.assert_clean();
}

#[test]
fn collapse_by_default_and_the_kinds_settings() {
    let mut fake = Fake::new("collapse-embeds").setting("collapse_by_default", json!(true)).setting("attachments", json!(false)).start();
    arrive(&mut fake, message(ID, embeds(), files(), 0));
    let folded = fake.decorate(ROOM, ID, "5", "look", false);
    assert_eq!(folded["hide_embeds"], true);
    assert!(folded.get("hide_media").is_none(), "attachments are off: {folded}");
    fake.click("message", "embeds", ID);
    assert!(fake.decorate(ROOM, ID, "5", "look", false).get("hide_embeds").is_none(), "opened by hand");
    fake.assert_clean();
}

#[test]
fn names_can_be_counts_and_states_can_go_unsaved() {
    let mut fake = Fake::new("collapse-embeds").setting("collapse_by_default", json!(true)).setting("names", json!(false)).setting("save_states", json!(false)).start();
    arrive(&mut fake, message(ID, embeds(), files(), 0));
    let folded = fake.decorate(ROOM, ID, "5", "look", false);
    assert!(row(&folded).contains("1 embed") && row(&folded).contains("2 attachments"), "{}", row(&folded));
    fake.click("message", "embeds", ID);
    assert!(fake.storage.get("states").is_none(), "nothing kept: {:?}", fake.storage);
    fake.assert_clean();
}

#[test]
fn states_are_kept_between_runs_and_old_ones_forgotten() {
    let mut fake = Fake::new("collapse-embeds")
        .stored("states", json!({ format!("e:{DIGITS}"): { "shown": false, "seen": 4_000_000_000_000_u64 }, "e:111111111111111111": { "shown": false, "seen": 1 } }))
        .start();
    assert!(fake.storage["states"].get("e:111111111111111111").is_none(), "older than the save duration: {:?}", fake.storage["states"]);
    arrive(&mut fake, message(ID, embeds(), json!([]), 0));
    assert_eq!(fake.decorate(ROOM, ID, "5", "look", false)["hide_embeds"], true);
    fake.assert_clean();
}

#[test]
fn a_message_it_has_not_seen_is_asked_for_once_and_then_drawn() {
    let mut fake = Fake::new("collapse-embeds")
        .answer("messages.get", |_| ports_harness::pending("later"))
        .start();
    assert!(fake.decorate(ROOM, ID, "5", "look", false).get("tree").is_none());
    assert!(fake.decorate(ROOM, ID, "5", "look", false).get("tree").is_none());
    assert_eq!(fake.called_with("messages.get").len(), 1);
    fake.finish("messages.get", ok(message(DIGITS, embeds(), json!([]), 0)));
    assert!(fake.called_with("ui.redecorate").len() >= 1);
    assert!(fake.decorate(ROOM, ID, "5", "look", false).get("tree").is_some());
    fake.assert_clean();
}

#[test]
fn history_of_an_opened_room_is_read() {
    let mut fake = Fake::new("collapse-embeds")
        .answer("messages.history", |_| ok(json!([message(DIGITS, embeds(), files(), 0)])))
        .start();
    fake.event("room_selected", Some(ROOM), None, true, json!({}));
    assert_eq!(fake.last("messages.history")["room"], ROOM);
    assert!(fake.decorate(ROOM, ID, "5", "look", false).get("tree").is_some());
    assert!(fake.called_with("messages.get").is_empty(), "history already told it");
    fake.assert_clean();
}

#[test]
fn starts_with_nothing_set() {
    let mut fake = Fake::new("collapse-embeds").start();
    assert!(fake.slots.contains_key("settings.page"));
    fake.assert_clean();
}
