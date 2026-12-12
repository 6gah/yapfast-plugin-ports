//! Custom Folder Icons in the helper: a folder's menu opens its window, Save marks the folder on the rail
//! (picture, open tint), Reset takes the mark back, and the page lists what was changed.
use ports_harness::{Fake, words};
use serde_json::{Value, json};

const GAMES: &str = "7";
const WORK: &str = "8";
const CDN: &str = "https://cdn.discordapp.com/icons/1/new.png";

fn rail() -> Vec<Value> {
    vec![
        json!({ "folder": { "id": GAMES, "name": "Games" }, "servers": ["1", "2"] }),
        json!({ "folder": { "id": WORK }, "servers": ["3"] }),
        json!({ "servers": ["4"] }),
    ]
}

fn fake() -> ports_harness::Builder {
    Fake::new("custom-folder-icons").answer("servers.list", |_| {
        ports_harness::ok(json!([{ "id": "3", "name": "Office", "icon": "" }, { "id": "4", "name": "Solo", "icon": "" }]))
    })
}

fn started() -> Fake {
    let mut fake = fake().start();
    fake.folders_change(rail());
    fake
}

fn target(id: &str) -> String {
    format!("discord-folder:{id}")
}

#[test]
fn starts_with_no_settings_and_marks_nothing() {
    let fake = Fake::new("custom-folder-icons").start();
    assert!(fake.places.is_empty());
    fake.assert_clean();
}

#[test]
fn the_menu_opens_the_window_and_save_marks_the_folder() {
    let mut fake = started();
    fake.menu("edit", &target(GAMES));
    let dialog = words(&fake.slots["dialog"]);
    assert!(dialog.contains("Change folder icon") && dialog.contains("Games") && dialog.contains("Folder Icon"), "{dialog}");
    fake.set_widget("dialog", "icon", CDN, "");
    fake.set_widget("dialog", "colour", "#12", "");
    fake.set_widget("dialog", "colour", "#00ff00", "");
    fake.keep_drawings("custom-folder-icons");
    fake.click("dialog", "save", "");
    assert_eq!(fake.storage["choices"][GAMES]["icon"], CDN);
    let mark = fake.place("folder", GAMES).expect("the folder is marked").clone();
    assert_eq!(mark["icon"], CDN);
    assert_eq!(mark["colour"], "#00ff00");
    assert!(fake.place("folder", WORK).is_none());
    assert!(fake.toasts.iter().any(|t| t.contains("Saved the icon of Games")), "{:?}", fake.toasts);
    fake.assert_clean();
}

#[test]
fn an_unnamed_folder_is_named_by_its_servers() {
    let mut fake = started();
    fake.menu("edit", &target(WORK));
    assert!(words(&fake.slots["dialog"]).contains("Office"));
    fake.assert_clean();
}

#[test]
fn reset_and_remove_take_the_mark_back() {
    let mut fake = fake().stored("choices", json!({ GAMES: { "icon": CDN }, WORK: { "colour": "#112233" } })).start();
    assert!(fake.place("folder", GAMES).is_some() && fake.place("folder", WORK).is_some(), "marked at start");
    fake.menu("reset", &target(GAMES));
    assert!(fake.place("folder", GAMES).is_none());
    assert!(fake.place("folder", WORK).is_some());
    // Resetting a folder that was never changed says nothing.
    let toasts = fake.toasts.len();
    fake.menu("reset", &target(GAMES));
    assert_eq!(fake.toasts.len(), toasts);
    // The window's own Unset button.
    fake.menu("edit", &target(WORK));
    fake.click("dialog", "reset", "");
    assert!(fake.place("folder", WORK).is_none());
    assert!(fake.storage["choices"].as_object().unwrap().is_empty());
    // A menu target that is no folder does nothing.
    fake.menu("edit", "discord:5");
    assert!(!fake.slots.contains_key("dialog"));
    fake.assert_clean();
}

#[test]
fn a_picture_off_discords_cdn_is_not_kept_and_says_so() {
    let mut fake = started();
    fake.menu("edit", &target(GAMES));
    fake.set_widget("dialog", "icon", "https://example.com/a.png", "");
    fake.click("dialog", "save", "");
    assert!(fake.place("folder", GAMES).is_none());
    assert!(fake.toasts.iter().any(|t| t.contains("not a Discord CDN picture")), "{:?}", fake.toasts);
    fake.menu("edit", &target(GAMES));
    fake.set_widget("dialog", "icon", "https://example.com/a.png", "");
    fake.set_widget("dialog", "colour", "#00ff00", "");
    fake.click("dialog", "save", "");
    let mark = fake.place("folder", GAMES).unwrap();
    assert!(mark.get("icon").is_none() && mark["colour"] == "#00ff00");
    fake.assert_clean();
}

#[test]
fn the_switch_hides_and_shows_the_marks() {
    let mut fake = fake().stored("choices", json!({ GAMES: { "icon": CDN } })).start();
    assert!(fake.place("folder", GAMES).is_some());
    fake.change(json!({ "show_icons": false }));
    assert!(fake.place("folder", GAMES).is_none(), "off: Yapfast's own folder");
    assert_eq!(fake.storage["choices"][GAMES]["icon"], CDN, "the choice stays saved");
    fake.change(json!({ "show_icons": true }));
    assert!(fake.place("folder", GAMES).is_some());
    fake.assert_clean();
}

#[test]
fn the_page_lists_changed_folders_and_edits_a_picked_one() {
    let mut fake = fake().stored("choices", json!({ GAMES: { "icon": CDN } })).start();
    fake.folders_change(rail());
    fake.input(json!({ "kind": "widget", "slot": "settings.page", "id": "#opened", "value": "", "subject": "" }));
    let page = format!("{} {}", words(&fake.slots["settings.page"]), fake.slots["settings.page"]);
    assert!(page.contains("Changed Folders") && page.contains("Games") && page.contains("Picture") && page.contains("Edit a folder"), "{page}");
    fake.keep_drawings("custom-folder-icons-page");
    fake.set_widget("settings.page", "pick", "Office", "");
    fake.click("settings.page", "edit_picked", "");
    assert!(words(&fake.slots["dialog"]).contains("Office"));
    fake.set_widget("dialog", "colour", "#abcdef", "");
    fake.click("dialog", "save", "");
    assert!(words(&fake.slots["settings.page"]).contains("Changed Folders \u{b7} 2"));
    fake.click("settings.page", &format!("remove.{WORK}"), "");
    assert!(fake.place("folder", WORK).is_none());
    fake.click("settings.page", "reset_all", "");
    assert!(words(&fake.slots["dialog"]).contains("reset every folder icon"));
    fake.click("dialog", "reset_all_yes", "");
    assert!(fake.storage["choices"].as_object().unwrap().is_empty());
    assert!(fake.place("folder", GAMES).is_none());
    fake.assert_clean();
}

#[test]
fn a_changed_list_is_followed() {
    let mut fake = started();
    fake.input(json!({ "kind": "widget", "slot": "settings.page", "id": "#opened", "value": "", "subject": "" }));
    fake.folders_change(vec![json!({ "folder": { "id": "9", "name": "Fresh" }, "servers": ["1"] })]);
    fake.menu("edit", &target("9"));
    assert!(words(&fake.slots["dialog"]).contains("Fresh"));
    fake.assert_clean();
}
