//! Better Formatting in the helper: buttons and keybinds wrap the draft.
use ports_harness::{Fake, ok, words};
use serde_json::json;

fn start(draft: &'static str) -> Fake {
    let mut fake = Fake::new("better-formatting-redux").answer("composer.get_draft", move |_| ok(json!(draft))).start();
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({ "id": "discord:1:2", "name": "general" }));
    fake
}

#[test]
fn three_buttons_draw_and_a_click_wraps_the_draft() {
    let mut fake = start("hello there");
    let drawn = words(&fake.slots["composer"]);
    assert!(drawn.contains('B') && drawn.contains('I') && drawn.contains('S'), "{drawn}");
    fake.click("composer", "fmt-bold", "discord:1:2");
    assert_eq!(fake.last("composer.get_draft")["room"], "discord:1:2");
    assert_eq!(fake.last("composer.set_draft")["body"], "**hello there**");
    fake.assert_clean();
}

#[test]
fn keybinds_reach_every_format_and_target_can_change() {
    let mut fake = start("one two");
    fake.change(json!({ "target": "word" }));
    fake.input(json!({ "kind": "keybind", "action": "code" }));
    assert_eq!(fake.last("composer.set_draft")["body"], "one `two`");
    fake.input(json!({ "kind": "keybind", "action": "spoiler" }));
    assert_eq!(fake.last("composer.set_draft")["body"], "one ||two||");
}

#[test]
fn an_empty_draft_says_so_and_buttons_follow_settings() {
    let mut fake = start("");
    fake.click("composer", "fmt-italic", "discord:1:2");
    assert!(fake.called_with("composer.set_draft").is_empty());
    assert!(fake.toasts.iter().any(|t| t.contains("Write something")));
    fake.change(json!({ "first": "none", "second": "none", "third": "none" }));
    assert!(!fake.slots.contains_key("composer"));
}

#[test]
fn drawn_for_the_screenshots() {
    let mut fake = start("a draft with some words");
    fake.click("composer", "fmt-italic", "discord:1:2");
    fake.assert_clean();
    fake.keep_drawings("better-formatting-redux");
}

#[test]
fn wrappers_convert_as_you_send_and_follow_the_settings() {
    let mut fake = start("");
    let sent = fake.send("discord:1:2", "say ^^hi^^ and ==hello== `^^code^^`");
    assert_eq!(sent["changed"]["draft"]["body"], "say ʰᶦ and HeLlO `^^code^^`", "{sent}");
    // Leet is off by default, as in the original.
    assert_eq!(fake.send("discord:1:2", "++leet++"), json!("unchanged"));
    fake.change(json!({ "leet_format": true, "superscript_wrapper": "^", "start_caps": false }));
    let sent = fake.send("discord:1:2", "++leet++ ^up^ ==ab==");
    assert_eq!(sent["changed"]["draft"]["body"], "1337 ᵘᵖ aB", "{sent}");
    // A custom format's button wraps the draft in its wrapper.
    fake.change(json!({ "first": "smallcaps", "button_style": "text" }));
    assert!(words(&fake.slots["composer"]).contains("Smallcaps"));
    fake.click("composer", "fmt-smallcaps", "discord:1:2");
    fake.assert_clean();
}

#[test]
fn the_settings_page_is_in_sections() {
    let fake = ports_harness::Fake::new("better-formatting-redux").start();
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("settings_form") && page.contains("\"Active formats\""), "{page}");
    fake.keep_drawings("better-formatting-redux-settings");
}
