//! Edit Channels in the helper: the channel menu opens the window, Save renames the row (ui.mark_row name) and marks its
//! colour, a category renames by its id and colours its channels, Reset and Remove take the mark back, and a renamed
//! channel's mention reads with its new name under messages.
use ports_harness::{Fake, ok, words};
use serde_json::{Value, json};

const GENERAL: &str = "discord:1:10";
const RANDOM: &str = "discord:1:11";
const TEXT: &str = "discord:1:9";

fn builder() -> ports_harness::Builder {
    Fake::new("edit-channels")
        .answer("servers.list", |_| ok(json!([{ "id": "1", "name": "Lantern" }])))
        .answer("rooms.list", |_| {
            ok(json!([
                { "id": GENERAL, "name": "general", "server": "1", "category_id": TEXT, "category_name": "TEXT" },
                { "id": RANDOM, "name": "random", "server": "1", "category_id": TEXT, "category_name": "TEXT" },
                { "id": "discord:@me:5", "name": "Ann", "dm": true },
            ]))
        })
        .answer("rooms.get", |_| ok(json!({ "id": TEXT, "name": "TEXT", "category": true })))
}

fn mark(fake: &Fake, room: &str) -> Option<Value> {
    fake.called_with("ui.mark_row").into_iter().rfind(|mark| mark["room"] == json!(room))
}

fn rename_general(fake: &mut Fake) {
    fake.menu("edit", GENERAL);
    let dialog = words(&fake.slots["dialog"]);
    assert!(dialog.contains("Local channel settings") && dialog.contains("general") && dialog.contains("Colour"), "{dialog}");
    assert!(!dialog.contains("Colour its channels"), "only a category colours its channels: {dialog}");
    fake.set_widget("dialog", "name", "the den", "");
    fake.set_widget("dialog", "colour", "#12", "");
    fake.set_widget("dialog", "colour", "#00ff00", "");
    fake.click("dialog", "save", "");
}

#[test]
fn starts_with_nothing_changed_and_marks_nothing() {
    let fake = builder().start();
    assert!(fake.called_with("ui.mark_row").is_empty());
    fake.assert_clean();
}

#[test]
fn save_renames_the_row_and_marks_its_colour() {
    let mut fake = builder().start();
    rename_general(&mut fake);
    assert_eq!(fake.storage["edits"][GENERAL]["name"], "the den");
    let general = mark(&fake, GENERAL).expect("the row is marked");
    assert_eq!(general["name"], "the den");
    assert_eq!(general["tooltip"], "Originally general");
    assert_eq!(general["badges"][0]["colour"], "#00ff00");
    assert!(mark(&fake, RANDOM).is_none(), "an unchanged channel is left alone");
    assert!(fake.toasts.iter().any(|t| t.contains("Saved general")), "{:?}", fake.toasts);
    fake.keep_drawings("edit-channels");
    fake.assert_clean();
}

#[test]
fn reset_and_remove_take_the_mark_back() {
    let mut fake = builder().stored("edits", json!({ GENERAL: { "name": "den" }, RANDOM: { "name": "dice" }, "discord:@me:5": { "name": "Annie" } })).start();
    assert!(mark(&fake, GENERAL).is_some() && mark(&fake, RANDOM).is_some() && mark(&fake, "discord:@me:5").is_some(), "a DM and channels are renamed at start");
    fake.menu("reset", GENERAL);
    assert!(fake.called_with("ui.clear_rows").iter().any(|call| call["room"] == json!(GENERAL)), "{:?}", fake.methods());
    assert!(fake.storage["edits"].get(GENERAL).is_none());
    let toasts = fake.toasts.len();
    fake.menu("reset", GENERAL);
    assert!(fake.toasts[toasts..].iter().any(|t| t.contains("Nothing to reset")), "{:?}", fake.toasts);
    // The page's Remove, by the channel's widget id.
    fake.click("settings.page", "remove.discord:1:11", "");
    assert!(fake.storage["edits"].get(RANDOM).is_none());
    fake.click("settings.page", "reset_all", "");
    assert!(words(&fake.slots["dialog"]).contains("Are you sure"));
    fake.click("dialog", "reset_all_yes", "");
    assert_eq!(fake.storage["edits"], json!({}));
    fake.keep_drawings("edit-channels");
    fake.assert_clean();
}

#[test]
fn a_category_renames_by_its_id_and_colours_its_channels() {
    let mut fake = builder().start();
    fake.menu("edit", TEXT);
    let dialog = words(&fake.slots["dialog"]);
    assert!(dialog.contains("Local category settings") && dialog.contains("Colour its channels"), "{dialog}");
    fake.set_widget("dialog", "name", "Words", "");
    fake.set_widget("dialog", "colour", "#ff0000", "");
    fake.click("dialog", "inherit", "");
    fake.click("dialog", "save", "");
    assert_eq!(mark(&fake, TEXT).unwrap()["name"], "Words");
    assert_eq!(mark(&fake, GENERAL).unwrap()["badges"][0]["colour"], "#ff0000", "a channel takes its category's colour");
    assert!(mark(&fake, GENERAL).unwrap().get("name").is_none());
    fake.keep_drawings("edit-channels");
    fake.assert_clean();
}

#[test]
fn a_mention_of_a_renamed_channel_reads_with_its_new_name() {
    let mut fake = builder().stored("edits", json!({ GENERAL: { "name": "the den" } })).start();
    let answer = fake.decorate_request(json!({ "room": RANDOM, "message": "d:1", "author": "5", "author_name": "Ann", "body": "see #general", "body_raw": "see <#10> and <#11>", "own": false, "pinned": false, "stickers": [] }));
    assert_eq!(answer["replace"], json!([{ "from": "<#10>", "to": "#the den" }]), "{answer}");
    let none = fake.decorate("discord:1:11", "d:2", "5", "plain words", false);
    assert!(none.is_null());
    let mut fake = builder().setting("mentions", json!(false)).stored("edits", json!({ GENERAL: { "name": "the den" } })).start();
    let off = fake.decorate_request(json!({ "room": RANDOM, "message": "d:3", "author": "5", "author_name": "Ann", "body": "see #general", "body_raw": "see <#10>", "own": false, "pinned": false, "stickers": [] }));
    assert!(off.is_null(), "the Mentions switch leaves mentions alone: {off}");
}

#[test]
fn the_switches_leave_the_list_alone() {
    let fake = builder().setting("channel_list", json!(false)).stored("edits", json!({ GENERAL: { "name": "den" } })).start();
    assert!(mark(&fake, GENERAL).is_none());
    fake.assert_clean();
    let fake = builder().setting("change_channel_icon", json!(false)).setting("add_original_tooltip", json!(false)).stored("edits", json!({ GENERAL: { "name": "den", "colour": "#00ff00" } })).start();
    let general = mark(&fake, GENERAL).unwrap();
    assert!(general.get("badges").is_none() && general.get("tooltip").is_none(), "{general}");
}
