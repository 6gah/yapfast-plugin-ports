//! Message Click Actions in the helper: a click or double-click with the keys held does what the settings say.
use ports_harness::{Fake, ok};
use serde_json::{Value, json};

const ROOM: &str = "discord:111111111111111111:222222222222222222";
const MSG: &str = "d:333333333333333333";

fn message(pinned: bool) -> Value {
    json!({ "id": MSG, "room": ROOM, "body": "hello\nthere", "body_raw": "hello <@444>\nthere", "at": 1, "pinned": pinned,
            "author": { "id": "444444444444444444", "name": "ann", "own": false } })
}

fn fake(settings: &[(&str, Value)]) -> Fake {
    let mut builder = Fake::new("message-click-actions")
        .running_clock()
        .answer("messages.get", |_| ok(message(false)));
    for (key, value) in settings {
        builder = builder.setting(key, value.clone());
    }
    let mut fake = builder.start();
    fake.event("room_selected", Some(ROOM), None, true, json!({}));
    fake.clear();
    fake
}

fn clicked(fake: &mut Fake, clicks: u8, own: bool, keys: &[&str]) {
    fake.message_click(ROOM, MSG, clicks, own, keys);
}

#[test]
fn starts_with_no_settings_and_draws_its_page() {
    let fake = Fake::new("message-click-actions").start();
    assert!(fake.slots.contains_key("settings.page"));
    fake.keep_drawings("message-click-actions");
    fake.assert_clean();
}

#[test]
fn double_click_edits_your_message_and_replies_to_others() {
    let mut fake = fake(&[]);
    clicked(&mut fake, 2, true, &[]);
    assert_eq!(fake.last("discord.start_edit"), json!({ "room": ROOM, "message": MSG }));
    assert!(fake.called_with("discord.start_reply").is_empty());
    clicked(&mut fake, 2, false, &[]);
    assert_eq!(fake.last("discord.start_reply"), json!({ "room": ROOM, "message": MSG }));
    assert_eq!(fake.called_with("discord.start_edit").len(), 1);
    fake.assert_clean();
}

#[test]
fn keys_must_match_exactly_and_a_plain_click_does_nothing() {
    let mut fake = fake(&[]);
    clicked(&mut fake, 1, false, &[]);
    clicked(&mut fake, 2, false, &["shift"]);
    clicked(&mut fake, 2, false, &["ctrl"]);
    clicked(&mut fake, 1, false, &["alt"]); // the default click action is none
    assert!(fake.calls.iter().all(|call| call.method.starts_with("app.") || call.method.starts_with("settings.")), "{:?}", fake.methods());
    fake.assert_clean();
}

#[test]
fn the_double_click_keys_move() {
    let mut fake = fake(&[("double_click_modifier", json!("shift"))]);
    clicked(&mut fake, 2, false, &[]);
    assert!(fake.called_with("discord.start_reply").is_empty());
    clicked(&mut fake, 2, false, &["shift"]);
    assert_eq!(fake.called_with("discord.start_reply").len(), 1);
}

#[test]
fn double_click_actions_can_be_turned_off_or_swapped() {
    let mut fake = fake(&[("double_click_action", json!("none")), ("double_click_others_action", json!("pin"))]);
    clicked(&mut fake, 2, true, &[]);
    assert!(fake.called_with("discord.start_edit").is_empty());
    clicked(&mut fake, 2, false, &[]);
    fake.finish("messages.pin", ok(json!(true)));
    assert_eq!(fake.last("messages.pin"), json!({ "room": ROOM, "message": MSG, "pinned": true }));
}

#[test]
fn edit_leaves_others_messages_alone() {
    let mut fake = fake(&[("double_click_others_action", json!("edit"))]);
    clicked(&mut fake, 2, false, &[]);
    assert!(fake.called_with("discord.start_edit").is_empty());
}

#[test]
fn edit_reply_picks_by_owner() {
    let mut fake = fake(&[("double_click_action", json!("edit_reply")), ("double_click_others_action", json!("edit_reply"))]);
    clicked(&mut fake, 2, true, &[]);
    clicked(&mut fake, 2, false, &[]);
    assert_eq!(fake.called_with("discord.start_edit").len(), 1);
    assert_eq!(fake.called_with("discord.start_reply").len(), 1);
}

#[test]
fn a_click_with_keys_held_runs_at_once_when_no_double_click_shares_them() {
    let mut fake = fake(&[("single_click_others_action", json!("copy_id")), ("single_click_others_modifier", json!("alt"))]);
    clicked(&mut fake, 1, false, &["alt"]);
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "333333333333333333" }));
    assert_eq!(fake.toasts, ["Message ID copied"]);
}

#[test]
fn delete_goes_at_once_and_says_so() {
    let mut fake = fake(&[("single_click_action", json!("delete")), ("single_click_modifier", json!("shift"))]);
    clicked(&mut fake, 1, true, &["shift"]);
    assert_eq!(fake.last("messages.delete"), json!({ "room": ROOM, "message": MSG }));
    assert_eq!(fake.toasts, ["Message deleted"]);
}

#[test]
fn the_page_warns_while_a_click_deletes() {
    let fake = fake(&[]);
    let before = ports_harness::words(&fake.slots["settings.page"]);
    assert!(!before.contains("goes at once"));
    let mut fake = self::fake(&[("double_click_others_action", json!("delete"))]);
    fake.change(json!({ "double_click_others_action": "delete" }));
    assert!(ports_harness::words(&fake.slots["settings.page"]).contains("goes at once"), "{}", ports_harness::words(&fake.slots["settings.page"]));
    fake.keep_drawings("message-click-actions-delete-warning");
}

#[test]
fn toasts_can_be_turned_off() {
    let mut fake = fake(&[("single_click_action", json!("copy_link")), ("single_click_modifier", json!("alt")), ("toasts", json!(false))]);
    clicked(&mut fake, 1, true, &["alt"]);
    assert_eq!(
        fake.last("clipboard.write"),
        json!({ "text": "https://discord.com/channels/111111111111111111/222222222222222222/333333333333333333" })
    );
    assert!(fake.toasts.is_empty());
}

#[test]
fn copies_read_the_message() {
    let mut fake = fake(&[("single_click_others_action", json!("copy_text")), ("single_click_others_modifier", json!("alt"))]);
    clicked(&mut fake, 1, false, &["alt"]);
    assert_eq!(fake.last("messages.get"), json!({ "room": ROOM, "message": MSG }));
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "hello\nthere" }));
    fake.change(json!({ "single_click_others_action": "copy_raw" }));
    clicked(&mut fake, 1, false, &["alt"]);
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "hello <@444>\nthere" }));
    fake.change(json!({ "single_click_others_action": "copy_user_id" }));
    clicked(&mut fake, 1, false, &["alt"]);
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "444444444444444444" }));
    assert_eq!(fake.toasts, ["Text copied", "Raw text copied", "User ID copied"]);
}

#[test]
fn pin_toggles_by_what_the_message_is() {
    let mut fake = fake(&[("single_click_others_action", json!("pin")), ("single_click_others_modifier", json!("ctrl+alt"))]);
    clicked(&mut fake, 1, false, &["ctrl", "alt"]);
    assert_eq!(fake.last("messages.pin"), json!({ "room": ROOM, "message": MSG, "pinned": true }));
    fake.finish("messages.pin", ok(json!(true)));
    assert_eq!(fake.toasts, ["Message pinned"]);
}

#[test]
fn pin_unpins_a_pinned_message() {
    let mut fake = Fake::new("message-click-actions")
        .answer("messages.get", |_| ok(message(true)))
        .setting("single_click_others_action", json!("pin"))
        .setting("single_click_others_modifier", json!("ctrl+alt"))
        .start();
    fake.message_click(ROOM, MSG, 1, false, &["ctrl", "alt"]);
    assert_eq!(fake.last("messages.pin"), json!({ "room": ROOM, "message": MSG, "pinned": false }));
    fake.finish("messages.pin", ok(json!(true)));
    assert_eq!(fake.toasts, ["Message unpinned"]);
}

#[test]
fn a_failed_pin_is_quiet() {
    let mut fake = fake(&[("single_click_others_action", json!("pin")), ("single_click_others_modifier", json!("ctrl+alt"))]);
    clicked(&mut fake, 1, false, &["ctrl", "alt"]);
    fake.finish("messages.pin", ports_harness::denied("no"));
    assert!(fake.toasts.is_empty());
    fake.assert_clean();
}

#[test]
fn quote_writes_the_lines_and_replies() {
    let mut fake = fake(&[("single_click_others_action", json!("quote")), ("single_click_others_modifier", json!("shift"))]);
    clicked(&mut fake, 1, false, &["shift"]);
    assert_eq!(fake.last("composer.insert"), json!({ "room": ROOM, "text": "> hello\n> there\n" }));
    assert_eq!(fake.last("discord.start_reply"), json!({ "room": ROOM, "message": MSG }));
    fake.change(json!({ "quote_with_reply": false }));
    fake.clear();
    clicked(&mut fake, 1, false, &["shift"]);
    assert!(fake.called_with("discord.start_reply").is_empty());
    assert_eq!(fake.called_with("composer.insert").len(), 1);
}

#[test]
fn react_toggles_the_first_emoji_and_adds_the_rest_a_pause_apart() {
    let mut fake = fake(&[
        ("double_click_action", json!("react")),
        ("react_emoji", json!("<:pog:123>")),
        ("add_additional_reacts", json!(true)),
        ("additional_react_emojis", json!("👍, 🔥 <:pog:123>")),
    ]);
    clicked(&mut fake, 2, true, &[]);
    assert_eq!(fake.called_with("messages.react"), [json!({ "room": ROOM, "message": MSG, "emoji": "pog:123" })]);
    fake.tick("react");
    assert_eq!(fake.last("messages.react"), json!({ "room": ROOM, "message": MSG, "emoji": "👍", "add": true }));
    fake.tick("react");
    assert_eq!(fake.last("messages.react"), json!({ "room": ROOM, "message": MSG, "emoji": "🔥", "add": true }));
    assert_eq!(fake.called_with("messages.react").len(), 3);
    fake.assert_clean();
}

#[test]
fn the_extra_emoji_stay_off_until_asked() {
    let mut fake = fake(&[("double_click_action", json!("react")), ("additional_react_emojis", json!("👍"))]);
    clicked(&mut fake, 2, true, &[]);
    assert_eq!(fake.called_with("messages.react"), [json!({ "room": ROOM, "message": MSG, "emoji": "💀" })]);
    fake.tick("react");
    assert_eq!(fake.called_with("messages.react").len(), 1);
}

#[test]
fn rows_map_more_clicks_and_win_over_the_settings() {
    let extra = json!([
        { "clicks": "double", "keys": "ctrl+alt", "whose": "any", "action": "copy_link", "on": true },
        { "clicks": "double", "keys": "none", "whose": "own", "action": "copy_id", "on": true },
        { "clicks": "double", "keys": "shift", "whose": "others", "action": "pin", "on": false },
    ]);
    let mut fake = fake(&[("extra", extra)]);
    clicked(&mut fake, 2, false, &["ctrl", "alt"]);
    assert!(fake.last("clipboard.write")["text"].as_str().unwrap().ends_with("/333333333333333333"));
    clicked(&mut fake, 2, true, &[]);
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "333333333333333333" }));
    assert!(fake.called_with("discord.start_edit").is_empty(), "the row beat the setting");
    clicked(&mut fake, 2, false, &["shift"]);
    assert!(fake.called_with("messages.pin").is_empty(), "an off row does nothing");
}

#[test]
fn a_click_waits_for_a_double_click_on_the_same_keys_and_gives_way_to_it() {
    let extra = json!([
        { "clicks": "single", "keys": "alt", "whose": "any", "action": "copy_id", "on": true },
        { "clicks": "double", "keys": "alt", "whose": "any", "action": "copy_link", "on": true },
    ]);
    let mut fake = fake(&[("extra", extra)]);
    // a click alone: the timer decides
    clicked(&mut fake, 1, false, &["alt"]);
    assert!(fake.called_with("clipboard.write").is_empty());
    fake.tick("click:1");
    assert_eq!(fake.called_with("clipboard.write").len(), 1);
    // a double-click as the window sends it: 1, 2, 1
    fake.clear();
    clicked(&mut fake, 1, false, &["alt"]);
    clicked(&mut fake, 2, false, &["alt"]);
    clicked(&mut fake, 1, false, &["alt"]);
    fake.tick("click:2");
    fake.tick("click:3");
    let writes = fake.called_with("clipboard.write");
    assert_eq!(writes.len(), 1, "{writes:?}");
    assert!(writes[0]["text"].as_str().unwrap().starts_with("https://discord.com/channels/"));
}

#[test]
fn a_stale_timer_does_nothing() {
    let mut fake = fake(&[]);
    fake.tick("click:99");
    fake.tick("react");
    fake.assert_clean();
}

#[test]
fn direct_messages_can_be_left_out() {
    let dm = "discord:@me:555555555555555555";
    let mut fake = fake(&[]);
    fake.message_click(dm, MSG, 2, false, &[]);
    assert_eq!(fake.called_with("discord.start_reply").len(), 1);
    fake.change(json!({ "disable_in_dms": true }));
    fake.message_click(dm, MSG, 2, false, &[]);
    assert_eq!(fake.called_with("discord.start_reply").len(), 1);
    fake.message_click(ROOM, MSG, 2, false, &[]);
    assert_eq!(fake.called_with("discord.start_reply").len(), 2);
}

#[test]
fn the_keybind_clears_the_message_box() {
    let mut fake = fake(&[]);
    fake.input(json!({ "kind": "keybind", "action": "clear_draft" }));
    assert_eq!(fake.last("composer.set_draft"), json!({ "room": ROOM, "body": "" }));
}

#[test]
fn an_unknown_setting_value_does_nothing() {
    let mut fake = fake(&[("double_click_action", json!("fly"))]);
    clicked(&mut fake, 2, true, &[]);
    assert!(fake.called_with("discord.start_edit").is_empty());
    fake.assert_clean();
}

#[test]
fn only_four_extra_emoji_are_sent() {
    let mut fake = fake(&[
        ("double_click_action", json!("react")),
        ("react_emoji", json!("💀")),
        ("add_additional_reacts", json!(true)),
        ("additional_react_emojis", json!("a:1 b:2 c:3 d:4 e:5 f:6")),
    ]);
    clicked(&mut fake, 2, true, &[]);
    for _ in 0..8 {
        fake.tick("react");
    }
    assert_eq!(fake.called_with("messages.react").len(), 5);
    fake.assert_clean();
}
