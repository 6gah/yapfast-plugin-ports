//! Signature in the helper: messages are signed while it is on, and the
//! switch, the menu row and the keybind turn it off and on.
use ports_harness::{Fake, words};
use serde_json::json;

#[test]
fn signs_until_switched_off() {
    let mut fake = Fake::new("signature").setting("name", json!("sent from Yapfast")).start();
    assert!(words(&fake.slots["composer"]).contains("Disable Signature"));
    let on = fake.slots["composer"].to_string();
    assert!(on.contains(r#""icon":"pencil-off""#) && on.contains(r#""selected":true"#), "the pen on a wash: {on}");
    // The shot draws the new state: the pen on its wash.
    fake.keep_drawings("signature");
    assert_eq!(fake.send("discord:1:2", "hello")["changed"]["draft"]["body"], "hello\n> sent from Yapfast");
    assert_eq!(fake.send("discord:1:2", "hello\n> sent from Yapfast"), json!("unchanged"));
    fake.click("composer", "toggle", "discord:1:2");
    let off = fake.slots["composer"].to_string();
    assert!(off.contains(r#""icon":"pencil""#) && !off.contains("selected"), "the same pen, bare: {off}");
    assert!(off.contains("Enable Signature"));
    assert_eq!(fake.send("discord:1:2", "hello"), json!("unchanged"));
    fake.menu("toggle", "discord:1:2");
    assert_eq!(fake.send("discord:1:2", "hello")["changed"]["draft"]["body"], "hello\n> sent from Yapfast");
    fake.input(json!({ "kind": "keybind", "action": "toggle" }));
    assert_eq!(fake.storage["on"], json!(false));
    fake.assert_clean();
}
