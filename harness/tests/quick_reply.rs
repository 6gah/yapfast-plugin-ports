//! Quick Reply in the helper: the four keybinds step through the room's
//! messages with start_reply / start_edit.
use ports_harness::{Fake, ok};
use serde_json::json;

const ROOM: &str = "discord:1:2";

fn message(id: &str, at: u64, author: &str, own: bool, bot: bool) -> serde_json::Value {
    json!({ "id": id, "room": ROOM, "body": "hi", "at": at,
            "author": { "id": author, "name": "n", "own": own, "bot": bot } })
}

fn fake(settings: &[(&str, serde_json::Value)]) -> Fake {
    // newest first, as messages.history answers
    let mut b = Fake::new("quick-reply")
        .answer("messages.history", |_| ok(json!([
            message("5", 5, "me", true, false),
            message("4", 4, "bot", false, true),
            message("3", 3, "bad", false, false),
            message("2", 2, "me", true, false),
            message("1", 1, "ann", false, false),
        ])))
        .answer("people.blocked", |_| ok(json!([{ "id": "bad", "name": "bad" }])));
    for (k, v) in settings {
        b = b.setting(k, v.clone());
    }
    let mut f = b.start();
    f.event("room_selected", Some(ROOM), None, true, json!({}));
    f
}

fn key(f: &mut Fake, action: &str) {
    f.input(json!({ "kind": "keybind", "action": action }));
}

#[test]
fn reply_steps_up_and_down_skipping_blocked() {
    let mut f = fake(&[]);
    key(&mut f, "reply_up");
    assert_eq!(f.last("discord.start_reply"), json!({ "room": ROOM, "message": "5" }));
    key(&mut f, "reply_up");
    assert_eq!(f.last("discord.start_reply")["message"], "4");
    key(&mut f, "reply_up");
    assert_eq!(f.last("discord.start_reply")["message"], "2", "3 is blocked");
    key(&mut f, "reply_down");
    assert_eq!(f.last("discord.start_reply")["message"], "4");
    assert_eq!(f.called_with("messages.jump_to").len(), 4, "scrolls to each message by default, as Vencord does");
    f.assert_clean();
}

#[test]
fn the_ends_stay_or_wrap() {
    let mut f = fake(&[]);
    for _ in 0..6 {
        key(&mut f, "reply_up");
    }
    assert_eq!(f.called_with("discord.start_reply").len(), 4, "1, 2, 4, 5 then it stays on the oldest: {:?}", f.called_with("discord.start_reply"));
    let mut w = fake(&[("at_end", json!("wrap"))]);
    for _ in 0..5 {
        key(&mut w, "reply_up");
    }
    assert_eq!(w.last("discord.start_reply")["message"], "5", "wrapped from the oldest");
}

#[test]
fn edit_only_your_own_and_settings_change_what_is_skipped() {
    let mut f = fake(&[]);
    key(&mut f, "edit_up");
    assert_eq!(f.last("discord.start_edit")["message"], "5");
    key(&mut f, "edit_up");
    assert_eq!(f.last("discord.start_edit")["message"], "2");
    key(&mut f, "edit_up");
    assert_eq!(f.called_with("discord.start_edit").len(), 2, "nothing older of yours");
    let mut g = fake(&[("ignore_blocked", json!(false)), ("ignore_bots", json!(true)), ("reply_own", json!(false)), ("jump", json!(true))]);
    key(&mut g, "reply_up");
    assert_eq!(g.last("discord.start_reply")["message"], "3", "bots and your own skipped, blocked kept");
    assert_eq!(g.last("messages.jump_to")["message"], "3");
}

#[test]
fn sending_and_new_messages_reset_and_extend() {
    let mut f = fake(&[]);
    key(&mut f, "reply_up");
    key(&mut f, "reply_up");
    f.event("message_create", Some(ROOM), Some("me"), true, message("6", 6, "me", true, false));
    key(&mut f, "reply_up");
    assert_eq!(f.last("discord.start_reply")["message"], "6", "after sending it starts at the newest");
    f.event("message_delete", Some(ROOM), None, false, json!({ "id": "6" }));
    f.event("room_selected", Some("discord:1:9"), None, true, json!({}));
    key(&mut f, "reply_up");
    assert_eq!(f.called_with("discord.start_reply").len(), 3, "an empty room does nothing");
}

#[test]
fn starts_with_no_settings_and_a_page() {
    let f = Fake::new("quick-reply").start();
    assert!(f.slots["settings.page"].to_string().contains("Which messages"));
    f.assert_clean();
}
