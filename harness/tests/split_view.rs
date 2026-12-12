//! Split View in the helper: every way in, the controls while a split shows
//! (Swap sides in its head, Ctrl+Tab, Ctrl+W, the unread dot), a row dragged
//! beside, the notification button and the reopening on start.
use ports_harness::{Fake, words};
use serde_json::json;

const A: &str = "discord:1:2";
const B: &str = "discord:1:3";
const C: &str = "discord:4:5";

fn started() -> Fake {
    let mut fake = Fake::new("split-view").start();
    fake.select_room(A);
    fake
}

fn called(fake: &Fake, method: &str) -> Vec<serde_json::Value> {
    fake.calls.iter().filter(|c| c.method == method).map(|c| c.payload.clone()).collect()
}

#[test]
fn it_starts_quietly_and_draws_nothing_without_a_split() {
    let fake = Fake::new("split-view").start();
    assert!(fake.calls.iter().all(|c| !["ui.open_beside", "ui.close_beside", "ui.swap_beside", "ui.toast", "discord.open_room", "notify.send"].contains(&c.method.as_str())), "{:?}", fake.calls);
    assert!(!fake.slots.contains_key("composer"));
    assert!(!fake.slots.contains_key("aside.header"));
    assert!(fake.slots["settings.page"].to_string().contains("Split view"));
    fake.assert_clean();
}

#[test]
fn the_manifest_names_the_menu_rows_and_clicks() {
    let fake = Fake::new("split-view").start();
    let menus = fake.manifest["menus"].as_array().unwrap();
    let targets: Vec<_> = menus.iter().map(|m| m["target"].as_str().unwrap()).collect();
    assert_eq!(targets, ["channel", "thread", "group_dm"]);
    assert!(menus.iter().all(|m| m["label"] == "Open in split view"));
    assert_eq!(fake.manifest["row_clicks"], json!(["ctrl", "middle"]));
    assert_eq!(fake.manifest["row_drags"], json!(["beside"]));
    // Ctrl+Tab and Ctrl+W, in the window alone and only while a split shows.
    let keys: Vec<_> = fake.manifest["keybinds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| (k["action"].as_str().unwrap(), k["default"].as_str().unwrap(), k["scope"].as_str().unwrap(), k["when"]["beside"].as_str().unwrap()))
        .collect();
    assert_eq!(keys, [("other_side", "Ctrl+Tab", "window", "split"), ("close", "Ctrl+W", "window", "split")]);
}

#[test]
fn the_menu_row_a_ctrl_click_and_a_middle_click_open_the_room_beside() {
    let mut fake = started();
    fake.input(json!({ "kind": "menu", "action": "open", "target": B }));
    assert_eq!(fake.api.beside.as_deref(), Some(B));
    fake.row_click(C, "ctrl");
    assert_eq!(fake.api.beside.as_deref(), Some(C));
    fake.row_click(B, "middle");
    assert_eq!(fake.api.beside.as_deref(), Some(B));
    assert!(called(&fake, "discord.open_room").is_empty(), "no plain opening");
    // Typing goes to the split's composer as it opens.
    assert_eq!(fake.api.focus.as_deref(), Some("beside"));
    fake.assert_clean();
}

#[test]
fn a_row_dragged_beside_opens_there_unless_its_setting_is_off() {
    let mut fake = started();
    fake.row_drop(B, "beside");
    assert_eq!(fake.api.beside.as_deref(), Some(B));
    // The open room dropped there moves to the split, the room before opening.
    fake.select_room(C);
    fake.row_drop(C, "beside");
    // (The fake doesn't move the conversation for discord.open_room, so it
    // refuses C beside itself; Yapfast shows it.)
    assert_eq!(called(&fake, "discord.open_room"), [json!({ "room": A })]);
    assert_eq!(called(&fake, "ui.open_beside").last(), Some(&json!({ "room": C })));
    let mut off = Fake::new("split-view").setting("split_drag", json!(false)).start();
    off.select_room(A);
    off.row_drop(B, "beside");
    assert!(called(&off, "ui.open_beside").is_empty(), "letting go does nothing");
}

#[test]
fn ctrl_clicking_the_open_room_moves_it_to_the_split_and_the_room_before_opens() {
    let mut fake = started();
    // Nothing before it: nothing to do.
    fake.row_click(A, "ctrl");
    assert!(fake.calls.iter().all(|c| c.method != "ui.open_beside" && c.method != "discord.open_room"));
    fake.select_room(B);
    fake.row_click(B, "ctrl");
    assert_eq!(called(&fake, "discord.open_room"), [json!({ "room": A })], "the conversation goes back");
    let order: Vec<_> = fake.calls.iter().map(|c| c.method.as_str()).filter(|m| *m == "discord.open_room" || *m == "ui.open_beside").collect();
    assert_eq!(order, ["discord.open_room", "ui.open_beside"]);
    assert_eq!(called(&fake, "ui.open_beside"), [json!({ "room": B })]);
}

#[test]
fn with_the_click_setting_off_the_clicks_open_the_room_plainly() {
    let mut fake = Fake::new("split-view").setting("split_click", json!(false)).start();
    fake.select_room(A);
    fake.row_click(B, "ctrl");
    assert_eq!(called(&fake, "discord.open_room"), [json!({ "room": B })]);
    assert!(called(&fake, "ui.open_beside").is_empty());
    // The menu row still works.
    fake.input(json!({ "kind": "menu", "action": "open", "target": C }));
    assert_eq!(fake.api.beside.as_deref(), Some(C));
}

#[test]
fn a_room_that_cannot_split_says_so_once() {
    let mut fake = started();
    fake.input(json!({ "kind": "menu", "action": "open", "target": "matrix:!a:b" }));
    assert!(called(&fake, "ui.open_beside").is_empty());
    assert_eq!(fake.toasts.len(), 1, "{:?}", fake.toasts);
    // The open room with no room before it has nowhere to go back to.
    fake.input(json!({ "kind": "menu", "action": "open", "target": A }));
    assert!(called(&fake, "ui.open_beside").is_empty());
    // Yapfast refuses a room it cannot show (here, the harness's rule: the open one).
    fake.select_room(B);
    fake.input(json!({ "kind": "menu", "action": "open", "target": C }));
    assert_eq!(fake.api.beside.as_deref(), Some(C));
}

#[test]
fn while_a_split_shows_its_head_has_swap_and_the_keys_move_typing_and_close() {
    let mut fake = started();
    fake.beside_change(Some(B), true);
    let tree = fake.slots["aside.header"].to_string();
    assert!(tree.contains("Swap sides") && tree.contains("arrows-left-right"), "{tree}");
    assert!(!fake.slots.contains_key("composer"), "nothing beside the composer");
    fake.keep_drawings("split-view-controls");
    fake.click("aside.header", "swap", B);
    assert_eq!((fake.api.open_room.as_deref(), fake.api.beside.as_deref()), (Some(B), Some(A)));
    // Ctrl+Tab moves typing to the other side; Ctrl+W closes the split.
    fake.input(json!({ "kind": "keybind", "action": "other_side" }));
    assert_eq!(fake.api.focus.as_deref(), Some("other"));
    fake.input(json!({ "kind": "keybind", "action": "close" }));
    assert_eq!(fake.api.beside, None);
    fake.beside_change(None, false);
    assert!(words(&fake.slots.get("aside.header").cloned().unwrap_or_default()).is_empty(), "the button goes with the split");
    fake.assert_clean();
}

#[test]
fn a_plugin_that_starts_with_a_room_open_learns_it_for_the_swap_button() {
    // The host has no room to give as the plugin starts and sends no
    // `room_selected`: the room is learned from the host later, on any event.
    let open = std::rc::Rc::new(std::cell::RefCell::new(None::<String>));
    let seen = open.clone();
    let mut fake = Fake::new("split-view")
        .answer("rooms.selected", move |_| match seen.borrow().as_deref() {
            Some(room) => json!({ "ok": { "id": room, "name": "room", "dm": false } }),
            None => json!({ "ok": null }),
        })
        .start();
    fake.api.open_room = Some(A.to_owned());
    *open.borrow_mut() = Some(A.to_owned());
    // The split opens (a menu row): its head has Swap sides at once.
    fake.input(json!({ "kind": "menu", "action": "open", "target": B }));
    fake.beside_change(Some(B), true);
    let tree = fake.slots["aside.header"].to_string();
    assert!(tree.contains("Swap sides"), "{tree}");
    assert!(called(&fake, "rooms.selected").len() >= 2, "asked again once a room was open");
    fake.assert_clean();
}

#[test]
fn a_plugin_that_starts_with_a_room_open_asks_for_it_at_once() {
    let mut fake = Fake::new("split-view").answer("rooms.selected", |_| json!({ "ok": { "id": A, "name": "room", "dm": false } })).start();
    fake.api.open_room = Some(A.to_owned());
    fake.beside_change(Some(B), true);
    assert!(fake.slots["aside.header"].to_string().contains("Swap sides"));
    assert!(!called(&fake, "rooms.selected").is_empty());
}

#[test]
fn after_a_swap_the_plugin_knows_which_room_is_open_and_which_is_beside() {
    let mut fake = started();
    fake.select_room(B);
    fake.select_room(C);
    fake.beside_change(Some(A), true);
    fake.click("aside.header", "swap", A);
    assert_eq!((fake.api.open_room.as_deref(), fake.api.beside.as_deref()), (Some(A), Some(C)));
    // Ctrl+click on the room that was open (C, now beside): it stays beside and
    // the conversation is not sent back to the room before it (B).
    fake.row_click(C, "ctrl");
    assert!(called(&fake, "discord.open_room").is_empty(), "{:?}", called(&fake, "discord.open_room"));
    // Ctrl+click on the open room (A) moves it beside and the room before it (C) opens.
    fake.row_click(A, "ctrl");
    assert_eq!(called(&fake, "discord.open_room"), [json!({ "room": C })]);
}

#[test]
fn someone_writing_in_the_split_while_typing_is_elsewhere_puts_a_dot_by_it() {
    let mut fake = started();
    fake.beside_change(Some(B), true);
    // Typing is in the split: no dot.
    fake.beside_focus(true);
    fake.event("message_create", Some(B), Some("9"), false, json!({}));
    assert!(!fake.api.beside_dot);
    // Typing moved to the conversation: a message from someone else there
    // dots it, one of the account's own doesn't.
    fake.beside_focus(false);
    fake.event("message_create", Some(B), Some("1"), true, json!({}));
    assert!(!fake.api.beside_dot, "its own message");
    fake.event("message_create", Some(A), Some("9"), false, json!({}));
    assert!(!fake.api.beside_dot, "the conversation's");
    fake.event("message_create", Some(B), Some("9"), false, json!({}));
    assert!(fake.api.beside_dot);
    // It goes as typing moves to it.
    fake.beside_focus(true);
    assert!(!fake.api.beside_dot);
    // With Unread dot off, none.
    let mut off = Fake::new("split-view").setting("split_dot", json!(false)).start();
    off.select_room(A);
    off.beside_change(Some(B), true);
    off.beside_focus(false);
    off.event("message_create", Some(B), Some("9"), false, json!({}));
    assert!(!off.api.beside_dot);
}

#[test]
fn a_thread_beside_is_not_a_split_and_draws_nothing() {
    let mut fake = started();
    fake.beside_change(Some("discord:1:9"), false);
    assert!(fake.slots.get("aside.header").is_none_or(|s| words(s).is_empty()));
    assert!(fake.storage.get("split_room").is_none());
    fake.input(json!({ "kind": "keybind", "action": "close" }));
    assert!(called(&fake, "ui.close_beside").is_empty());
}

#[test]
fn the_split_is_kept_and_comes_back_on_the_next_start() {
    let mut fake = started();
    fake.beside_change(Some(B), true);
    assert_eq!(fake.storage["split_room"], json!(B));
    fake.beside_change(None, false);
    assert!(fake.storage.get("split_room").is_none_or(|v| v.is_null()), "closing forgets it");

    let mut next = Fake::new("split-view").stored("split_room", json!(B)).start();
    next.select_room(A);
    assert_eq!(called(&next, "ui.open_beside"), [json!({ "room": B })]);
    next.assert_clean();
}

#[test]
fn the_kept_room_is_not_reopened_when_it_is_the_open_one_or_the_setting_is_off() {
    let mut fake = Fake::new("split-view").stored("split_room", json!(A)).start();
    fake.select_room(A);
    assert!(called(&fake, "ui.open_beside").is_empty());
    let mut off = Fake::new("split-view").stored("split_room", json!(B)).setting("split_restore", json!(false)).start();
    off.select_room(A);
    assert!(called(&off, "ui.open_beside").is_empty());
    assert!(off.storage.get("split_room").is_none_or(|v| v.is_null()), "turning it off forgets the room: {:?}", off.storage);
}

#[test]
fn turning_the_switch_off_closes_the_split() {
    let mut fake = started();
    fake.beside_change(Some(B), true);
    fake.change(json!({ "split_view": false }));
    assert_eq!(called(&fake, "ui.close_beside").len(), 1);
    assert!(fake.slots.get("aside.header").is_none_or(|s| words(s).is_empty()));
    fake.row_click(C, "ctrl");
    assert_eq!(called(&fake, "discord.open_room"), [json!({ "room": C })], "a taken click still opens the room");
    fake.input(json!({ "kind": "menu", "action": "open", "target": C }));
    assert!(called(&fake, "ui.open_beside").is_empty());
}

#[test]
fn a_notification_gets_the_button_after_open_and_the_button_opens_the_room_beside() {
    let mut fake = started();
    let outcome = fake.notification(json!({ "room": B, "title": "Ann in #general", "body": "hi" }));
    let shown = &outcome["changed"]["notification"];
    assert_eq!(shown["title"], "Ann in #general", "Yapfast's own notification, its words kept: {outcome}");
    assert_eq!(shown["buttons"], json!([{ "id": format!("split|{B}"), "label": "Open in split view" }]));
    assert!(fake.api.notifications.is_empty(), "no notification of the plugin's own");
    fake.notification_click(&format!("split|{B}"));
    assert_eq!(fake.api.beside.as_deref(), Some(B));
    let off = Fake::new("split-view").setting("split_notify", json!(false)).start();
    let mut off = off;
    assert_eq!(off.notification(json!({ "room": B })), json!("unchanged"));
    fake.assert_clean();
}

#[test]
fn a_notification_is_left_alone_when_it_would_not_show_or_is_for_a_room_in_view() {
    let mut fake = started();
    assert_eq!(fake.notification(json!({ "room": A })), json!("unchanged"), "the open room");
    assert_eq!(fake.notification(json!({ "room": B, "dnd": true, "show": false })), json!("unchanged"), "Do Not Disturb");
    assert_eq!(fake.notification(json!({ "room": B, "show": false })), json!("unchanged"), "held back");
    assert_eq!(fake.notification(json!({ "room": "matrix:!a:b" })), json!("unchanged"));
    fake.beside_change(Some(C), true);
    assert_eq!(fake.notification(json!({ "room": C })), json!("unchanged"), "the split's room");
    assert!(fake.api.notifications.is_empty());
}
