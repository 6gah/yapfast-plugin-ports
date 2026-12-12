//! Duplicate Category in the helper: the row on a category opens Create Category (name, Copy Permissions), Create
//! makes the category with the source's overwrites (or none).
use ports_harness::real;
use ports_harness::{Fake, ok, words};
use serde_json::{Value, json};

const GUILD: &str = real::GUILD;
const CATEGORY: &str = "discord:1300000000000000001:1300000000000000099";
const CHANNEL: &str = "discord:1300000000000000001:1300000000000000100";

fn overwrites() -> Vec<Value> {
    vec![
        json!({ "id": GUILD, "kind": "role", "allow": "0", "deny": "1024" }),
        json!({ "id": "1300000000000000040", "kind": "role", "allow": "1024", "deny": "0" }),
    ]
}

fn fake() -> Fake {
    Fake::new("duplicate-category")
        .answer("rooms.get", |asked| if asked["room"] == CATEGORY { ok(json!({ "id": CATEGORY, "name": "Staff", "category": true, "server": GUILD, "network": "discord", "dm": false })) } else { ok(Value::Null) })
        .room_overwrites(overwrites(), "16", false)
        .answer("channels.create", |_| ok(json!({ "room": "discord:1300000000000000001:1300000000000000200" })))
        .start()
}

#[test]
fn starts_with_no_settings() {
    let fake = Fake::new("duplicate-category").start();
    fake.assert_clean();
}

#[test]
fn the_manifest_row_is_for_managers_only() {
    let fake = Fake::new("duplicate-category").start();
    let row = &fake.manifest["menus"][0];
    assert_eq!(row["label"], "Duplicate category");
    assert_eq!(row["when"], json!({ "permission": "manage_channels" }));
}

#[test]
fn the_dialog_opens_with_a_name_and_the_switch_on() {
    let mut fake = fake();
    fake.menu("duplicate", CATEGORY);
    let dialog = words(&fake.slots["dialog"]);
    assert!(dialog.contains("Create Category") && dialog.contains("Category Name") && dialog.contains("Copy Permissions") && dialog.contains("Cancel"), "{dialog}");
    assert!(fake.called_with("channels.create").is_empty(), "nothing made until Create");
    fake.keep_drawings("duplicate-category");
    assert_eq!(fake.called_with("rooms.overwrites"), vec![json!({ "room": CATEGORY })]);
    fake.assert_clean();
}

#[test]
fn create_copies_the_overwrites_under_the_name_asked() {
    let mut fake = fake();
    fake.menu("duplicate", CATEGORY);
    fake.set_widget("dialog", "name", "  Staff 2  ", "");
    fake.click("dialog", "create", "");
    let made = fake.called_with("channels.create");
    assert_eq!(made.len(), 1);
    assert_eq!(made[0]["name"], "Staff 2");
    assert_eq!(made[0]["kind"], "category");
    assert_eq!(made[0]["server"], "1300000000000000001");
    assert_eq!(made[0]["overwrites"], json!(overwrites()));
    assert!(fake.toasts.iter().any(|t| t.contains("Category created")), "{:?}", fake.toasts);
    assert!(!fake.slots.contains_key("dialog"), "the dialog closes");
    fake.assert_clean();
}

#[test]
fn the_switch_off_makes_it_with_the_defaults() {
    let mut fake = fake();
    fake.menu("duplicate", CATEGORY);
    fake.set_widget("dialog", "name", "Plain", "");
    fake.click("dialog", "copy", "");
    fake.click("dialog", "create", "");
    let made = fake.called_with("channels.create");
    assert_eq!(made.len(), 1);
    assert!(made[0].get("overwrites").is_none(), "{:?}", made[0]);
    fake.assert_clean();
}

#[test]
fn settings_choose_the_starting_switch_and_name() {
    let mut fake = Fake::new("duplicate-category")
        .setting("copy_permissions", json!(false))
        .setting("default_name", json!("Archive"))
        .answer("rooms.get", |_| ok(Value::Null))
        .room_overwrites(overwrites(), "16", false)
        .answer("channels.create", |_| ok(json!({ "room": "discord:1:2" })))
        .start();
    fake.menu("duplicate", CATEGORY);
    fake.click("dialog", "create", "");
    let made = fake.called_with("channels.create");
    assert_eq!(made[0]["name"], "Archive");
    assert!(made[0].get("overwrites").is_none());
    fake.assert_clean();
}

#[test]
fn a_blank_name_asks_for_one_and_makes_nothing() {
    let mut fake = fake();
    fake.menu("duplicate", CATEGORY);
    fake.set_widget("dialog", "name", "   ", "");
    fake.click("dialog", "create", "");
    assert!(fake.called_with("channels.create").is_empty());
    assert!(words(&fake.slots["dialog"]).contains("Give the category a name"));
    fake.assert_clean();
}

#[test]
fn a_failed_create_stays_in_the_dialog_with_the_error() {
    // Discord answers both calls later, as the real host does.
    let mut fake = Fake::new("duplicate-category").answer("rooms.get", |_| ok(Value::Null)).start();
    fake.menu("duplicate", CATEGORY);
    fake.finish("rooms.overwrites", ok(json!({ "overwrites": overwrites(), "permissions": "16", "hidden": false })));
    fake.click("dialog", "create", "");
    assert!(words(&fake.slots["dialog"]).contains("Creating..."));
    fake.click("dialog", "create", "");
    assert_eq!(fake.called_with("channels.create").len(), 1, "a second click while it is out asks nothing");
    fake.finish("channels.create", json!({ "error": { "message": "Missing Permissions" } }));
    let dialog = words(&fake.slots["dialog"]);
    assert!(dialog.contains("Could not create the category") && dialog.contains("Create Category"), "{dialog}");
    assert!(fake.toasts.iter().all(|t| !t.contains("created")));
    fake.assert_clean();
}

#[test]
fn create_waits_for_the_overwrites_when_they_are_late() {
    let mut fake = Fake::new("duplicate-category").answer("rooms.get", |_| ok(Value::Null)).start();
    fake.menu("duplicate", CATEGORY);
    fake.click("dialog", "create", "");
    assert!(fake.called_with("channels.create").is_empty(), "the overwrites have not come");
    fake.finish("rooms.overwrites", ok(json!({ "overwrites": overwrites(), "permissions": "16", "hidden": false })));
    let made = fake.called_with("channels.create");
    assert_eq!(made.len(), 1);
    assert_eq!(made[0]["overwrites"], json!(overwrites()));
    fake.finish("channels.create", ok(json!({ "room": "discord:1:2" })));
    assert!(fake.toasts.iter().any(|t| t.contains("Category created")));
    assert!(!fake.slots.contains_key("dialog"));
    fake.assert_clean();
}

#[test]
fn unreadable_overwrites_say_so_and_the_switch_off_still_works() {
    let mut fake = Fake::new("duplicate-category").answer("rooms.get", |_| ok(Value::Null)).start();
    fake.menu("duplicate", CATEGORY);
    fake.finish("rooms.overwrites", json!({ "error": { "message": "no" } }));
    fake.click("dialog", "create", "");
    assert!(fake.called_with("channels.create").is_empty());
    assert!(words(&fake.slots["dialog"]).contains("could not be read"));
    fake.click("dialog", "copy", "");
    fake.click("dialog", "create", "");
    assert_eq!(fake.called_with("channels.create").len(), 1);
    fake.assert_clean();
}

#[test]
fn the_dialog_starts_on_the_categorys_name() {
    let mut fake = fake();
    fake.menu("duplicate", CATEGORY);
    assert!(words(&fake.slots["dialog"]).contains("Staff"), "{}", words(&fake.slots["dialog"]));
    assert_eq!(fake.manifest["menus"][0]["target"], "category");
    fake.assert_clean();
}

#[test]
fn cancel_closes_it_and_makes_nothing() {
    let mut fake = fake();
    fake.menu("duplicate", CATEGORY);
    fake.click("dialog", "cancel", "");
    assert!(!fake.slots.contains_key("dialog"));
    assert!(fake.called_with("channels.create").is_empty());
    fake.assert_clean();
}
