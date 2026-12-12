//! Folding Lists in the helper: the folds it asks for from the settings, the
//! pins it keeps across restarts, and Ctrl+Shift+B.
use ports_harness::Fake;
use serde_json::json;

fn folds(fake: &Fake) -> serde_json::Value {
    fake.api.folds.clone().unwrap_or_default()
}

#[test]
fn it_folds_both_lists_with_the_pull_requests_defaults() {
    let fake = Fake::new("folding-lists").start();
    let asked = folds(&fake);
    let sidebar = &asked["sidebar"];
    assert_eq!((sidebar["open_ms"].clone(), sidebar["close_ms"].clone()), (json!(120), json!(300)));
    assert_eq!(sidebar["animate_ms"], 250, "Extra animations on slides");
    assert_eq!(sidebar["shadow"], true);
    assert_eq!(sidebar["pin_button"], true);
    assert_eq!(sidebar["pinned"], false);
    assert_eq!(sidebar["sliver"], json!({ "unread": true, "voice": true, "server_icon": true }));
    assert!(sidebar.get("width").is_none(), "Yapfast's 34 px");
    assert!(asked["members"].is_object(), "{asked}");
    assert!(asked["members"].get("sliver").is_none());
    assert!(fake.slots["settings.page"].to_string().contains("Side panels"));
    fake.assert_clean();
}

#[test]
fn the_settings_reach_the_fold_as_they_change() {
    let mut fake = Fake::new("folding-lists").start();
    fake.change(json!({ "unroll_delay": 400, "animations": false, "folded_voice": false, "unrolled_shadow": false }));
    let sidebar = folds(&fake)["sidebar"].clone();
    assert_eq!(sidebar["open_ms"], 400);
    assert_eq!(sidebar["animate_ms"], 0, "it snaps");
    assert_eq!(sidebar["shadow"], false);
    assert_eq!(sidebar["sliver"]["voice"], false);
    fake.change(json!({ "fold_members": false }));
    assert!(folds(&fake)["members"].is_null(), "the member list unfolds");
    fake.change(json!({ "fold_channels": false }));
    assert!(fake.api.folds.is_none(), "both unfolded: {:?}", fake.api.folds);
}

#[test]
fn a_pin_is_kept_and_asked_for_on_the_next_start() {
    let mut fake = Fake::new("folding-lists").start();
    fake.pane_fold("sidebar", true, true);
    assert_eq!(fake.storage["pin_channels"], json!(true));
    fake.pane_fold("members", true, true);
    fake.pane_fold("members", false, false);
    assert_eq!(fake.storage["pin_members"], json!(false));
    let next = Fake::new("folding-lists").stored("pin_channels", json!(true)).start();
    assert_eq!(folds(&next)["sidebar"]["pinned"], true);
    assert_eq!(folds(&next)["members"]["pinned"], false);
}

#[test]
fn ctrl_shift_b_pins_and_unpins_the_channel_list_while_it_folds() {
    let mut fake = Fake::new("folding-lists").start();
    let key = &fake.manifest["keybinds"][0];
    assert_eq!((key["default"].as_str(), key["scope"].as_str()), (Some("Ctrl+Shift+B"), Some("window")));
    fake.input(json!({ "kind": "keybind", "action": "pin_channels" }));
    assert_eq!(fake.api.pins, [("sidebar".to_owned(), true)]);
    fake.pane_fold("sidebar", true, true);
    fake.input(json!({ "kind": "keybind", "action": "pin_channels" }));
    assert_eq!(fake.api.pins.last(), Some(&("sidebar".to_owned(), false)));
    let mut off = Fake::new("folding-lists").setting("fold_channels", json!(false)).start();
    off.input(json!({ "kind": "keybind", "action": "pin_channels" }));
    assert!(off.api.pins.is_empty(), "nothing folds to pin");
}
