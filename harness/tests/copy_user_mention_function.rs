//! Copy User Mention with the real host's menu targets: a person's menu names
//! them by the bare snowflake; a `discord:` one (the timeline's) copies the
//! same Discord mention.
use ports_harness::Fake;
use ports_harness::real;
use serde_json::json;

#[test]
fn the_person_menu_copies_a_snowflake_mention() {
    let mut fake = Fake::new("copy-user-mention").start();
    fake.menu("copy", &real::menu_person(real::BOB));
    assert_eq!(fake.last("clipboard.write"), json!({ "text": format!("<@{}>", real::BOB) }));
    fake.menu("copy", &real::person_id(real::ALICE));
    assert_eq!(fake.last("clipboard.write")["text"], format!("<@{}>", real::ALICE), "a discord: target copies the same mention");
    assert!(fake.toasts.is_empty(), "silent by default, as the original");
    fake.change(json!({ "toast": true }));
    fake.menu("copy", &real::menu_person(real::BOB));
    assert!(fake.toasts.last().unwrap().contains(&format!("<@{}>", real::BOB)));
}
