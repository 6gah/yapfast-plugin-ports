//! Hide Media in the helper: the button hides and shows a message's media.
use ports_harness::{Fake, words};
use serde_json::json;

const ID: &str = "d:123456789012345678";

fn plain(d: &serde_json::Value) -> bool {
    ["tree", "annotation", "marks", "hide", "hide_media"].iter().all(|k| d.get(k).is_none())
}

#[test]
fn the_hover_button_hides_and_shows_again() {
    let mut fake = Fake::new("hide-media").start();
    assert!(fake.slots.contains_key("message.actions"));
    assert!(plain(&fake.decorate("discord:1:2", ID, "9", "look", false)));
    fake.click("message.actions", "toggle", ID);
    assert_eq!(fake.storage["ids"], json!(["123456789012345678"]));
    let hidden = fake.decorate("discord:1:2", ID, "9", "look", false);
    assert_eq!(hidden["hide_media"], true, "{hidden}");
    assert!(words(&hidden["tree"]).contains("Media Hidden"));
    fake.click("message", "toggle", ID);
    assert!(plain(&fake.decorate("discord:1:2", ID, "9", "look", false)));
    assert!(fake.methods().contains(&"ui.redecorate".to_owned()));
    fake.assert_clean();
}

#[test]
fn the_command_clears_everything_and_the_line_can_go() {
    let mut fake = Fake::new("hide-media")
        .stored("ids", json!(["111111111111111111", "222222222222222222", "333333333333333333"]))
        .setting("placeholder", json!(false))
        .setting("button", json!(false))
        .start();
    assert!(!fake.slots.contains_key("message.actions"));
    let hidden = fake.decorate("discord:1:2", "d:222222222222222222", "9", "x", false);
    assert_eq!(hidden["hide_media"], true);
    assert!(hidden.get("tree").is_none());
    assert_eq!(fake.command("unhide-media", json!({}))["notice"]["text"], "Showing the media of 3 messages again");
    assert_eq!(fake.storage["ids"], json!([]));
}

#[test]
fn drawn_for_the_screenshots() {
    let mut fake = Fake::new("hide-media").start();
    fake.click("message.actions", "toggle", "d:1");
    fake.decorate("discord:1:2", "d:1", "9", "look at this", false);
    fake.assert_clean();
    fake.keep_drawings("hide-media");
}
