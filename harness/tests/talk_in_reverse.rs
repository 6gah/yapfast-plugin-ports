//! Talk In Reverse in the helper: the switch turns sending backwards on.
use ports_harness::{Fake, words};
use serde_json::json;

#[test]
fn the_switch_reverses_what_is_sent() {
    let mut fake = Fake::new("talk-in-reverse").start();
    assert!(words(&fake.slots["composer"]).contains("Enable Reverse Message"));
    assert_eq!(fake.send("discord:1:2", "hello"), json!("unchanged"));
    fake.click("composer", "toggle", "discord:1:2");
    assert!(words(&fake.slots["composer"]).contains("Disable Reverse Message"));
    let button = &fake.slots["composer"]["rows"][0]["cells"][0];
    assert_eq!((button["selected"].clone(), button["tone"].clone()), (json!(true), json!("success")), "green wash when on");
    assert!(fake.toasts.is_empty(), "the button shows the state, no toast");
    assert!(fake.storage.get("on").is_none(), "the switch is not kept, as the original's");
    assert_eq!(fake.send("discord:1:2", "hello world")["changed"]["draft"]["body"], "dlrow olleh");
    fake.input(json!({ "kind": "keybind", "action": "toggle" }));
    assert_eq!(fake.send("discord:1:2", "hello"), json!("unchanged"));
    assert!(fake.slots["composer"]["rows"][0]["cells"][0].get("tone").is_none(), "plain when off");
    // The drawing the screenshots keep is the lit one.
    fake.click("composer", "toggle", "discord:1:2");
    fake.keep_drawings("talk-in-reverse");
    fake.assert_clean();
}

#[test]
fn modes_and_kept_parts() {
    let mut fake = Fake::new("talk-in-reverse")
        .setting("mode", json!("each_word"))
        .setting("keep", json!(true))
        .start();
    fake.click("composer", "toggle", "discord:1:2");
    let out = fake.send("discord:1:2", "abc https://x.y `no`");
    assert_eq!(out["changed"]["draft"]["body"], "cba https://x.y `no`", "{out}");
}
