//! Game Activity Toggle, function pass: the exact `discord.set_activity` payload, the settings
//! that move the button, and the user-menu row the real host can (not) show.
use ports_harness::{Fake, denied, real};
use serde_json::json;

fn sets(fake: &Fake) -> Vec<serde_json::Value> {
    fake.called_with("discord.set_activity")
}

#[test]
fn the_wire_payload_is_only_enabled_and_a_menu_target_is_ignored() {
    let mut fake = Fake::new("game-activity-toggle").start();
    // The user menu's target is a BARE snowflake (own or not): it must not matter or leak.
    fake.menu("toggle", &real::menu_person(real::ME));
    fake.click("account.panel", "toggle", "");
    fake.menu("toggle", &real::person_id(real::ALICE));
    assert_eq!(sets(&fake), [json!({ "enabled": false }), json!({ "enabled": true }), json!({ "enabled": false })]);
    for call in &fake.calls {
        let text = call.payload.to_string();
        assert!(!text.contains(real::ME) && !text.contains("discord:"), "{} leaked {text}", call.method);
    }
    fake.assert_clean();
}

#[test]
fn place_and_button_settings_move_or_remove_the_button() {
    let mut fake = Fake::new("game-activity-toggle").setting("place", json!("voice")).start();
    assert!(fake.slots.contains_key("voice.panel") && !fake.slots.contains_key("account.panel"));
    fake.change(json!({ "place": "call" }));
    assert!(fake.slots.contains_key("call.actions") && !fake.slots.contains_key("voice.panel"));
    fake.change(json!({ "show_button": false }));
    assert!(!fake.slots.contains_key("call.actions"));
    // Keys still work with the button gone.
    fake.input(json!({ "kind": "keybind", "action": "disable" }));
    assert_eq!(sets(&fake), [json!({ "enabled": false })]);
}

#[test]
fn hidden_state_is_restored_at_start_only_when_asked_and_a_refusal_rolls_back() {
    let fake = Fake::new("game-activity-toggle").stored("shown", json!(false)).setting("restore", json!(true)).start();
    assert_eq!(sets(&fake), [json!({ "enabled": false })], "restore asks the host once");
    let fake = Fake::new("game-activity-toggle").stored("shown", json!(false)).setting("restore", json!(false)).start();
    assert!(sets(&fake).is_empty());
    let mut refused = Fake::new("game-activity-toggle").answer("discord.set_activity", |_| denied("not now")).start();
    refused.click("account.panel", "toggle", "");
    assert_eq!(refused.storage["shown"], json!(true), "the refused change is undone");
    assert!(refused.toasts.last().unwrap().contains("not now"));
}

#[test]
fn the_menu_row_is_gated_on_own_which_the_real_host_never_matches() {
    // Manifest fact for the host-bugs list (seed #5): `when.own` on the user menu.
    let fake = Fake::new("game-activity-toggle").start();
    assert_eq!(fake.manifest["menus"][0]["when"]["own"], true);
}
