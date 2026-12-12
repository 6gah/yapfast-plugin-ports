//! Edit Servers in the helper: a server's menu opens its window, Save marks its rail tile (name, picture, tint),
//! Reset takes the mark back, and the page lists what was changed.
use ports_harness::{Fake, words};
use serde_json::json;

const LANTERN: &str = "111111111111111111";
const OTHER: &str = "222222222222222222";
const CDN: &str = "https://cdn.discordapp.com/icons/1/new.png";

fn servers() -> serde_json::Value {
    json!([
        { "id": LANTERN, "name": "Lantern", "icon": "https://cdn.discordapp.com/icons/1/a.png" },
        { "id": OTHER, "name": "Other", "icon": "" },
    ])
}

fn fake() -> ports_harness::Builder {
    Fake::new("edit-servers").answer("servers.list", |_| ports_harness::ok(servers()))
}

#[test]
fn starts_with_no_settings_and_marks_nothing() {
    let fake = Fake::new("edit-servers").start();
    assert!(fake.places.is_empty());
    fake.assert_clean();
}

#[test]
fn the_menu_opens_the_window_and_save_marks_the_tile() {
    let mut fake = fake().start();
    fake.menu("edit", &format!("discord:{LANTERN}"));
    let dialog = words(&fake.slots["dialog"]);
    assert!(dialog.contains("Local server settings") && dialog.contains("Lantern") && dialog.contains("Server Icon"), "{dialog}");
    fake.set_widget("dialog", "name", "Home", "");
    fake.set_widget("dialog", "icon", CDN, "");
    fake.set_widget("dialog", "colour", "#12", "");
    fake.set_widget("dialog", "colour", "#00ff00", "");
    fake.keep_drawings("edit-servers");
    fake.click("dialog", "save", "");
    assert_eq!(fake.storage["edits"][LANTERN]["name"], "Home");
    let mark = fake.place("server", LANTERN).expect("the tile is marked").clone();
    assert_eq!(mark["name"], "Home");
    assert_eq!(mark["icon"], CDN);
    assert_eq!(mark["colour"], "#00ff00");
    assert_eq!(mark["tooltip"], "Originally Lantern");
    assert!(fake.place("server", OTHER).is_none());
    assert!(fake.toasts.iter().any(|t| t.contains("Saved Lantern")), "{:?}", fake.toasts);
    fake.assert_clean();
}

#[test]
fn reset_and_remove_take_the_mark_back() {
    let mut fake = fake().stored("edits", json!({ LANTERN: { "name": "Home" }, OTHER: { "name": "Two" } })).start();
    assert!(fake.place("server", LANTERN).is_some() && fake.place("server", OTHER).is_some(), "marked at start");
    fake.menu("reset", LANTERN);
    assert!(fake.place("server", LANTERN).is_none());
    assert!(fake.place("server", OTHER).is_some());
    // Resetting a server that was never changed says nothing.
    let toasts = fake.toasts.len();
    fake.menu("reset", LANTERN);
    assert_eq!(fake.toasts.len(), toasts);
    // The window's own Reset button.
    fake.menu("edit", OTHER);
    fake.click("dialog", "reset", "");
    assert!(fake.place("server", OTHER).is_none());
    assert!(fake.storage["edits"].as_object().unwrap().is_empty());
    fake.assert_clean();
}

#[test]
fn a_picture_off_discords_cdn_is_not_kept_and_says_so() {
    let mut fake = fake().start();
    fake.menu("edit", LANTERN);
    fake.set_widget("dialog", "name", "Home", "");
    fake.set_widget("dialog", "icon", "https://example.com/a.png", "");
    fake.click("dialog", "save", "");
    let mark = fake.place("server", LANTERN).unwrap();
    assert!(mark.get("icon").is_none());
    assert!(fake.toasts.iter().any(|t| t.contains("not a Discord CDN picture")), "{:?}", fake.toasts);
    // Nothing the rail can show: nothing is saved.
    fake.menu("edit", OTHER);
    fake.set_widget("dialog", "icon", "https://example.com/a.png", "");
    fake.click("dialog", "save", "");
    assert!(fake.place("server", OTHER).is_none());
    fake.assert_clean();
}

#[test]
fn the_settings_change_the_marks() {
    let mut fake = fake().stored("edits", json!({ LANTERN: { "name": "Home" } })).start();
    assert_eq!(fake.place("server", LANTERN).unwrap()["tooltip"], "Originally Lantern");
    fake.change(json!({ "add_original_tooltip": false }));
    assert!(fake.place("server", LANTERN).unwrap().get("tooltip").is_none());
    fake.change(json!({ "guild_list": false }));
    assert!(fake.place("server", LANTERN).is_none(), "off: the rail shows Discord's names");
    assert_eq!(fake.storage["edits"][LANTERN]["name"], "Home", "the edits stay saved");
    fake.change(json!({ "guild_list": true }));
    assert!(fake.place("server", LANTERN).is_some());
    fake.assert_clean();
}

#[test]
fn the_page_lists_changed_servers_and_edits_a_picked_one() {
    let mut fake = fake().stored("edits", json!({ LANTERN: { "name": "Home", "colour": "#00ff00" } })).start();
    fake.input(json!({ "kind": "widget", "slot": "settings.page", "id": "#opened", "value": "", "subject": "" }));
    let page = format!("{} {}", words(&fake.slots["settings.page"]), fake.slots["settings.page"]);
    assert!(page.contains("Changed Servers") && page.contains("Name Home") && page.contains("#00ff00") && page.contains("Reset all") && page.contains("Edit a server"), "{page}");
    fake.keep_drawings("edit-servers-page");
    fake.set_widget("settings.page", "pick", "Other", "");
    fake.click("settings.page", "edit_picked", "");
    assert!(words(&fake.slots["dialog"]).contains("Other"));
    fake.set_widget("dialog", "name", "Two", "");
    fake.click("dialog", "save", "");
    assert!(words(&fake.slots["settings.page"]).contains("Changed Servers \u{b7} 2"));
    // Remove one, then Reset all asks first.
    fake.click("settings.page", &format!("remove.{OTHER}"), "");
    assert!(fake.place("server", OTHER).is_none());
    fake.click("settings.page", "reset_all", "");
    assert!(words(&fake.slots["dialog"]).contains("Are you sure you want to reset all Servers?"));
    fake.click("dialog", "reset_all_yes", "");
    assert!(fake.storage["edits"].as_object().unwrap().is_empty());
    assert!(fake.place("server", LANTERN).is_none());
    fake.assert_clean();
}

#[test]
fn a_joined_server_is_listed_and_same_named_servers_pick_by_id() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    let asked = Arc::new(AtomicUsize::new(0));
    let seen = asked.clone();
    let mut fake = Fake::new("edit-servers")
        .answer("servers.list", move |_| {
            if seen.fetch_add(1, Ordering::SeqCst) == 0 {
                ports_harness::ok(servers())
            } else {
                ports_harness::ok(json!([
                    { "id": LANTERN, "name": "Lantern", "icon": "" },
                    { "id": OTHER, "name": "Lantern", "icon": "" },
                ]))
            }
        })
        .start();
    fake.input(json!({ "kind": "widget", "slot": "settings.page", "id": "#opened", "value": "", "subject": "" }));
    let before = asked.load(Ordering::SeqCst);
    fake.event("server_join", None, None, true, json!({ "server": "discord:9", "name": "Lantern" }));
    assert!(asked.load(Ordering::SeqCst) > before, "the list is asked again on a join");
    fake.set_widget("settings.page", "pick", &format!("Lantern \u{b7} {OTHER}"), "");
    fake.click("settings.page", "edit_picked", "");
    fake.set_widget("dialog", "name", "Second", "");
    fake.click("dialog", "save", "");
    assert!(fake.place("server", OTHER).is_some());
    assert!(fake.place("server", LANTERN).is_none());
    fake.assert_clean();
}
