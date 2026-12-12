//! More Quick Reactions in the helper: the hover bar and the menu react.
use ports_harness::{Fake, words};
use serde_json::json;

#[test]
fn buttons_react() {
    let mut fake = Fake::new("more-quick-reactions").start();
    assert!(words(&fake.slots["message.actions"]).contains('👍'));
    assert!(words(&fake.slots["menu.message"]).contains("😂"));
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({}));
    fake.click("message.actions", "r1", "d:77");
    assert_eq!(fake.last("messages.react"), json!({ "room": "discord:1:2", "message": "d:77", "emoji": "❤️", "add": true }));
    fake.click("menu.message", "r4", "d:77");
    assert_eq!(fake.last("messages.react")["emoji"], "😢");
    // Vencord's five by default: the sixth isn't offered.
    assert!(!words(&fake.slots["menu.message"]).contains("🔥"));
    fake.change(json!({ "reaction_count": 6 }));
    assert!(words(&fake.slots["menu.message"]).contains("🔥"));
    fake.keep_drawings("more-quick-reactions");
    fake.assert_clean();
}

#[test]
fn the_list_is_a_setting() {
    let mut fake = Fake::new("more-quick-reactions")
        .setting("emojis", json!("🗿 🎉"))
        .setting("menu", json!(false))
        .start();
    assert!(!fake.slots.contains_key("menu.message"));
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({}));
    fake.click("message.actions", "r0", "d:1");
    assert_eq!(fake.last("messages.react")["emoji"], "🗿");
}
