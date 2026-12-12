//! Hide servers in the helper: Hide server / Hide folder from the rail's menus,
//! the marks on the rail, the Hidden servers button and its dialog, the
//! settings page and the two settings.
use ports_harness::{Fake, ok, words};
use serde_json::{Value, json};

fn list() -> Value {
    json!([{ "id": "1", "name": "the hangout", "icon": "https://cdn.discordapp.com/icons/1/a.png", "muted": false },
           { "id": "2", "name": "raid night", "muted": false },
           { "id": "3", "name": "book club", "muted": false }])
}

fn start(settings: &[(&str, Value)], stored: &[(&str, Value)]) -> Fake {
    let mut builder = Fake::new("hide-servers").answer("servers.list", |_| ok(list()));
    for (key, value) in settings {
        builder = builder.setting(key, value.clone());
    }
    for (key, value) in stored {
        builder = builder.stored(key, value.clone());
    }
    let mut fake = builder.start();
    fake.api.rail = vec![json!({ "servers": ["1"] }), json!({ "folder": { "id": "f1", "name": "Games" }, "servers": ["2", "3"] })];
    fake.settle();
    fake
}

fn hidden(fake: &Fake, place: &str, id: &str) -> bool {
    fake.place(place, id).is_some_and(|mark| mark["hidden"] == true)
}

fn button_badge(fake: &Fake) -> Option<String> {
    fake.place("rail_item", "hidden").map(|mark| mark["badges"][0]["text"].as_str().unwrap_or_default().to_owned())
}

#[test]
fn starts_with_nothing_hidden_and_a_page() {
    let fake = start(&[], &[]);
    assert!(hidden(&fake, "rail_item", "hidden"), "the button is off the rail with nothing hidden");
    assert!(fake.places.len() == 1, "{:?}", fake.places);
    assert!(words(&fake.slots["settings.page"]).contains("Nothing is hidden"));
    fake.assert_clean();
}

#[test]
fn hide_server_marks_the_tile_hidden_and_counts_it_on_the_button() {
    let mut fake = start(&[], &[]);
    fake.menu("hide_server", "1");
    assert!(hidden(&fake, "server", "1"));
    assert_eq!(button_badge(&fake).as_deref(), Some("1"));
    assert!(fake.place("rail_item", "hidden").unwrap()["tooltip"].as_str().unwrap().contains("1 server hidden"));
    assert!(fake.toasts.last().unwrap().contains("the hangout is hidden"), "{:?}", fake.toasts);
    assert_eq!(fake.storage["hidden_servers"], json!(["1"]));
    // The same menu again changes nothing and says nothing more.
    let toasts = fake.toasts.len();
    fake.menu("hide_server", "discord:1");
    assert_eq!(fake.toasts.len(), toasts);
    fake.assert_clean();
}

#[test]
fn hiding_the_open_server_says_it_stays_until_another_opens() {
    let mut fake = Fake::new("hide-servers")
        .answer("servers.list", |_| ok(list()))
        .answer("rooms.selected", |_| ok(json!({ "id": "discord:1:9", "name": "general", "network": "discord", "server": "1" })))
        .start();
    fake.settle();
    fake.menu("hide_server", "1");
    assert!(fake.toasts.last().unwrap().contains("leaves the rail when you open another server"), "{:?}", fake.toasts);
    fake.menu("hide_server", "2");
    assert!(!fake.toasts.last().unwrap().contains("open another server"), "{:?}", fake.toasts);
    fake.assert_clean();
}

#[test]
fn the_header_menu_hides_too() {
    let mut fake = start(&[], &[]);
    fake.menu("hide_server", "discord:2");
    assert!(hidden(&fake, "server", "2"));
    fake.assert_clean();
}

#[test]
fn hide_folder_hides_the_folder_and_counts_its_servers() {
    let mut fake = start(&[], &[]);
    fake.menu("hide_folder", "discord-folder:f1");
    assert!(hidden(&fake, "folder", "f1"));
    assert_eq!(button_badge(&fake).as_deref(), Some("2"), "its two servers");
    assert_eq!(fake.storage["hidden_folders"], json!(["f1"]));
    fake.assert_clean();
}

#[test]
fn the_button_lists_what_is_hidden_and_show_brings_one_back() {
    let mut fake = start(&[], &[("hidden_servers", json!(["1", "3"])), ("hidden_folders", json!(["f1"]))]);
    assert!(hidden(&fake, "server", "1") && hidden(&fake, "folder", "f1"), "marked at start");
    fake.menu("hidden", "");
    let dialog = fake.slots["dialog"].to_string();
    fake.keep_drawings("hide-servers");
    assert!(dialog.contains("Hidden servers") && dialog.contains("Games") && dialog.contains("the hangout") && dialog.contains("book club"), "{dialog}");
    assert!(!dialog.contains("raid night"));
    fake.click("dialog", "s.1", "");
    assert!(fake.place("server", "1").is_none(), "its mark is taken back");
    assert!(hidden(&fake, "server", "3"));
    assert!(!fake.slots["dialog"].to_string().contains("the hangout"), "the row went");
    fake.click("dialog", "f.f1", "");
    assert!(fake.place("folder", "f1").is_none());
    assert_eq!(button_badge(&fake).as_deref(), Some("1"));
    fake.click("dialog", "close", "");
    assert!(!fake.slots.contains_key("dialog"));
    assert_eq!(fake.storage["hidden_servers"], json!(["3"]));
    assert_eq!(fake.storage["hidden_folders"], json!([]));
    fake.assert_clean();
}

#[test]
fn show_all_empties_the_lists_and_the_button() {
    let mut fake = start(&[], &[("hidden_servers", json!(["1", "2"])), ("hidden_folders", json!(["f1"]))]);
    fake.menu("hidden", "");
    fake.click("dialog", "show_all", "");
    assert!(hidden(&fake, "rail_item", "hidden") && fake.places.len() == 1, "{:?}", fake.places);
    assert!(words(&fake.slots["dialog"]).contains("Nothing is hidden"));
    assert!(fake.toasts.last().unwrap().contains("back on the rail"));
    fake.assert_clean();
}

#[test]
fn the_settings_page_lists_them_and_shows_them_again() {
    let mut fake = start(&[], &[("hidden_servers", json!(["2"]))]);
    fake.input(json!({ "kind": "widget", "slot": "settings.page", "id": "#opened", "value": "", "subject": "" }));
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("raid night") && page.contains("Show all") && page.contains("show_indicator"), "{page}");
    fake.click("settings.page", "s.2", "");
    assert!(fake.place("server", "2").is_none());
    assert!(words(&fake.slots["settings.page"]).contains("Nothing is hidden"));
    fake.assert_clean();
}

#[test]
fn a_server_left_is_not_counted_nor_listed() {
    let fake = start(&[], &[("hidden_servers", json!(["1", "99"]))]);
    assert_eq!(button_badge(&fake).as_deref(), Some("1"));
    fake.assert_clean();
}

#[test]
fn show_indicator_off_takes_the_button_away() {
    let mut fake = start(&[("show_indicator", json!(false))], &[]);
    fake.menu("hide_server", "1");
    assert!(hidden(&fake, "server", "1"));
    assert!(hidden(&fake, "rail_item", "hidden"));
    assert_eq!(button_badge(&fake).as_deref(), Some(""));
    fake.assert_clean();
}

#[test]
fn tell_me_off_hides_quietly() {
    let mut fake = start(&[("tell_me", json!(false))], &[]);
    fake.menu("hide_server", "1");
    fake.menu("hide_folder", "f1");
    assert!(fake.toasts.is_empty(), "{:?}", fake.toasts);
    assert!(hidden(&fake, "server", "1") && hidden(&fake, "folder", "f1"));
    fake.assert_clean();
}

#[test]
fn a_failed_servers_list_is_quiet() {
    let mut fake = Fake::new("hide-servers").answer("servers.list", |_| ports_harness::denied("no")).stored("hidden_servers", json!(["1"])).start();
    fake.menu("hidden", "");
    assert!(hidden(&fake, "server", "1"), "still hidden from the stored list");
    assert!(fake.slots.contains_key("dialog"));
}
