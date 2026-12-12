//! Channel Tabs in the helper: the strip opens with the open room as its tab, the plus button and a channel's
//! menu add tabs, a tab's click and close move the open tab, keybinds cycle and close, the sidebar's channel
//! switch follows the settings, a tab is bookmarked and the bookmark bar shows, and the strip goes when hidden.
use ports_harness::{Fake, ok};
use serde_json::{Value, json};

const GENERAL: &str = "discord:1:2";
const RANDOM: &str = "discord:1:3";
const DEV: &str = "discord:1:4";

fn builder() -> ports_harness::Builder {
    Fake::new("channel-tabs")
        .answer("rooms.selected", |_| ok(json!({ "id": GENERAL, "name": "general", "server": "1", "dm": false })))
        .answer("rooms.list", |_| {
            ok(json!([
                { "id": GENERAL, "name": "general", "server": "1" },
                { "id": RANDOM, "name": "random", "server": "1" },
                { "id": DEV, "name": "dev", "server": "1" },
                { "id": "discord:@me:9", "name": "Ann", "dm": true },
            ]))
        })
}

/// The strip the plugin last set.
fn strip(fake: &Fake) -> Value {
    fake.slots.get("tabs").cloned().unwrap_or(Value::Null)
}

fn tab_rooms(fake: &Fake) -> Vec<String> {
    strip(fake)["tabs"]
        .as_array()
        .map(|tabs| tabs.iter().map(|tab| tab["room"].as_str().unwrap_or_default().to_owned()).collect())
        .unwrap_or_default()
}

fn active_room(fake: &Fake) -> Option<String> {
    strip(fake)["tabs"]
        .as_array()?
        .iter()
        .find(|tab| tab["active"] == true)
        .map(|tab| tab["room"].as_str().unwrap_or_default().to_owned())
}

fn select_room(fake: &mut Fake, room: &str, name: &str) {
    fake.event("room_selected", Some(room), None, false, json!({ "id": room, "name": name, "server": "1", "dm": false }));
}

#[test]
fn the_strip_opens_with_the_open_room_and_the_plus_button_adds_a_tab() {
    let mut fake = builder().start();
    assert_eq!(tab_rooms(&fake), [GENERAL]);
    assert_eq!(active_room(&fake).as_deref(), Some(GENERAL));
    let set = strip(&fake);
    assert_eq!(set["add_button"], true);
    assert_eq!(set["position"], "top");
    assert_eq!(set["tabs"][0]["label"], "general");
    fake.input(json!({ "kind": "tab_add" }));
    assert_eq!(tab_rooms(&fake), [GENERAL, GENERAL]);
    assert!(fake.called_with("ui.set_tabs").len() >= 2);
    fake.assert_clean();
}

#[test]
fn a_channels_menu_opens_it_in_a_new_tab_and_switches_to_it() {
    let mut fake = builder().start();
    fake.menu("open_tab", RANDOM);
    assert_eq!(tab_rooms(&fake), [GENERAL, RANDOM]);
    assert_eq!(active_room(&fake).as_deref(), Some(RANDOM), "open_in_new_tab_auto_switch is on");
    let opened = fake.last("discord.open_room");
    assert_eq!(opened["room"], RANDOM, "the plugin opens the room of the tab it moved to");
    // The window reports the room it opened: the tabs stay as they are.
    select_room(&mut fake, RANDOM, "random");
    assert_eq!(tab_rooms(&fake), [GENERAL, RANDOM]);
    fake.assert_clean();
}

#[test]
fn a_tabs_click_moves_the_open_tab_and_a_close_goes_to_the_most_recent() {
    let mut fake = builder().start();
    fake.menu("open_tab", RANDOM);
    fake.menu("open_tab", DEV);
    assert_eq!(active_room(&fake).as_deref(), Some(DEV));
    // The window opened general already when the first tab was clicked.
    fake.input(json!({ "kind": "tab_select", "id": "t1" }));
    select_room(&mut fake, GENERAL, "general");
    assert_eq!(active_room(&fake).as_deref(), Some(GENERAL));
    fake.input(json!({ "kind": "tab_select", "id": "t3" }));
    select_room(&mut fake, DEV, "dev");
    fake.input(json!({ "kind": "tab_close", "id": "t3" }));
    assert_eq!(tab_rooms(&fake), [GENERAL, RANDOM]);
    assert_eq!(active_room(&fake).as_deref(), Some(GENERAL), "the most recently used tab");
    assert_eq!(fake.last("discord.open_room")["room"], GENERAL);
    // The last tab never closes.
    fake.input(json!({ "kind": "tab_close", "id": "t2" }));
    fake.input(json!({ "kind": "tab_close", "id": "t1" }));
    assert_eq!(tab_rooms(&fake), [GENERAL]);
    fake.assert_clean();
}

#[test]
fn a_drag_reorders_and_the_keybinds_cycle_close_and_reopen() {
    let mut fake = builder().start();
    fake.menu("open_tab", RANDOM);
    fake.menu("open_tab", DEV);
    fake.input(json!({ "kind": "tab_reorder", "id": "t1", "to": 2 }));
    assert_eq!(tab_rooms(&fake), [RANDOM, DEV, GENERAL]);
    fake.input(json!({ "kind": "keybind", "action": "tab_1" }));
    assert_eq!(active_room(&fake).as_deref(), Some(RANDOM));
    fake.input(json!({ "kind": "keybind", "action": "next_tab" }));
    assert_eq!(active_room(&fake).as_deref(), Some(DEV));
    fake.input(json!({ "kind": "keybind", "action": "previous_tab" }));
    assert_eq!(active_room(&fake).as_deref(), Some(RANDOM));
    fake.input(json!({ "kind": "keybind", "action": "close_tab" }));
    assert_eq!(tab_rooms(&fake), [DEV, GENERAL]);
    fake.input(json!({ "kind": "keybind", "action": "reopen_tab" }));
    assert_eq!(tab_rooms(&fake), [DEV, GENERAL, RANDOM]);
    assert_eq!(active_room(&fake).as_deref(), Some(RANDOM));
    // The number keys reach three tabs by default and no more than the count.
    fake.change(json!({ "number_key_switch_count": 1 }));
    fake.input(json!({ "kind": "keybind", "action": "tab_2" }));
    assert_eq!(active_room(&fake).as_deref(), Some(RANDOM));
    fake.input(json!({ "kind": "keybind", "action": "tab_1" }));
    assert_eq!(active_room(&fake).as_deref(), Some(DEV));
    fake.assert_clean();
}

#[test]
fn the_sidebars_switch_follows_the_tab_settings() {
    let mut fake = builder().start();
    // By default the current tab follows the person.
    select_room(&mut fake, RANDOM, "random");
    assert_eq!(tab_rooms(&fake), [RANDOM]);
    // A new tab for each channel.
    fake.change(json!({ "create_new_tab_if_not_exists": true }));
    select_room(&mut fake, DEV, "dev");
    assert_eq!(tab_rooms(&fake), [RANDOM, DEV]);
    assert_eq!(active_room(&fake).as_deref(), Some(DEV));
    // Switch to the existing tab rather than a new one.
    fake.change(json!({ "switch_to_existing_tab": true }));
    select_room(&mut fake, RANDOM, "random");
    assert_eq!(tab_rooms(&fake), [RANDOM, DEV]);
    assert_eq!(active_room(&fake).as_deref(), Some(RANDOM));
    // One tab per server reuses the server's tab; Open in new tab bypasses it, as the original's menu does.
    fake.change(json!({ "one_tab_per_server": true, "create_new_tab_if_not_exists": false }));
    fake.input(json!({ "kind": "tab_add" }));
    assert_eq!(tab_rooms(&fake).len(), 2, "no third tab for the same server");
    fake.menu("open_tab", GENERAL);
    assert_eq!(tab_rooms(&fake).len(), 3, "the menu bypasses the limit");
    fake.assert_clean();
}

#[test]
fn a_tab_is_bookmarked_and_the_bookmark_bar_and_look_follow_the_settings() {
    let mut fake = builder().start();
    fake.menu("tab_bookmark", "t1");
    let set = strip(&fake);
    assert_eq!(set["bookmarks"][0]["room"], GENERAL);
    assert_eq!(set["bookmarks"][0]["id"], "b0");
    assert_eq!(set["bookmarks"][0]["label"], "general");
    // A bookmark opens apart from the tabs: the tabs stay, nothing is active.
    fake.menu("open_tab", RANDOM);
    fake.input(json!({ "kind": "tab_select", "id": "b0", "bookmark": true }));
    select_room(&mut fake, GENERAL, "general");
    assert_eq!(tab_rooms(&fake), [GENERAL, RANDOM]);
    assert_eq!(active_room(&fake), None, "viewing a bookmark lights no tab");
    fake.change(json!({ "show_bookmark_bar": false, "tab_bar_position": "bottom", "show_tab_numbers": true, "tab_number_position": "right", "wider_tabs_and_bookmarks": true }));
    let set = strip(&fake);
    assert!(set["bookmarks"].as_array().is_none_or(Vec::is_empty));
    assert_eq!(set["position"], "bottom");
    assert_eq!(set["numbers"], "right");
    assert_eq!(set["width_percent"], 133);
    // A compact tab, and the strip hidden.
    fake.menu("tab_compact", "t1");
    assert_eq!(strip(&fake)["tabs"][0]["compact"], true);
    fake.change(json!({ "show_tab_bar": false }));
    assert!(fake.slots.get("tabs").is_none(), "cleared");
    assert!(!fake.called_with("ui.clear_tabs").is_empty());
    fake.assert_clean();
}

#[test]
fn the_tabs_come_back_at_start_when_remembered() {
    let saved = json!([{ "id": 1, "room": GENERAL, "compact": false }, { "id": 2, "room": RANDOM, "compact": true }]);
    let fake = builder()
        .setting("on_startup", json!("remember"))
        .stored("open_tabs", saved)
        .stored("open_index", json!(0))
        .start();
    assert_eq!(tab_rooms(&fake), [GENERAL, RANDOM]);
    assert_eq!(active_room(&fake).as_deref(), Some(GENERAL));
    assert_eq!(strip(&fake)["tabs"][1]["compact"], true, "a compact tab that isn't selected stays compact");
    assert!(fake.called_with("discord.open_room").is_empty(), "the open room is the remembered tab's already");
    fake.assert_clean();
}

#[test]
fn the_tab_menu_rows_compact_and_close() {
    let mut fake = builder().start();
    fake.menu("open_tab", RANDOM);
    fake.menu("tab_compact", "t1");
    assert_eq!(strip(&fake)["tabs"][0]["compact"], true);
    fake.menu("tab_close", "t2");
    assert_eq!(tab_rooms(&fake), [GENERAL]);
    fake.assert_clean();
}
