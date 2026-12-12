//! Copy Status URLs in the helper: the person's row reads their profile and
//! the member list and copies the links of what they're doing.
use ports_harness::{Fake, ok, pending, words};
use serde_json::json;

const ADA: &str = "343383572805058560";

fn profile() -> serde_json::Value {
    ok(json!({ "id": ADA, "name": "Ada", "username": "ada", "created_ms": 1,
        "bio": "site: https://ada.dev",
        "connections": [{ "kind": "github", "name": "ada", "verified": true, "url": "https://github.com/ada" }],
        "activities": [{ "kind": "streaming", "name": "Twitch", "details": "building things", "url": "https://www.twitch.tv/ada" }] }))
}

#[test]
fn one_link_is_copied_and_several_are_listed() {
    let mut fake = Fake::new("copy-status-urls").answer("people.profile", |_| pending("profile"))
        .answer("people.members", |_| ok(json!([{ "id": ADA, "name": "Ada", "roles": [], "activity": "come watch!" }])))
        .start();
    fake.menu("copy", ADA);
    assert_eq!(fake.waiting("people.profile"), vec![json!({ "person": ADA })]);
    fake.finish("people.profile", profile());
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "https://www.twitch.tv/ada" }));
    assert!(fake.toasts.iter().any(|t| t == "Copied URL"), "{:?}", fake.toasts);

    // Their status' link, connections and bio too: a list.
    fake.change(json!({ "connections": true, "bio": true }));
    fake.clear();
    fake.menu("copy", ADA);
    fake.finish("people.profile", profile());
    assert!(fake.called_with("clipboard.write").is_empty());
    let shown = words(&fake.slots["dialog"]);
    assert!(shown.contains("https://www.twitch.tv/ada") && shown.contains("https://github.com/ada") && shown.contains("https://ada.dev"), "{shown}");
    fake.keep_drawings("copy-status-urls");
    fake.click("dialog", "copy.1", "");
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "https://github.com/ada" }));
    fake.click("dialog", "copy.all", "");
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "https://www.twitch.tv/ada\nhttps://github.com/ada\nhttps://ada.dev" }));
    fake.assert_clean();
}

#[test]
fn a_custom_status_link_counts_and_none_is_said() {
    let mut fake = Fake::new("copy-status-urls").answer("people.profile", |_| pending("profile"))
        .answer("people.members", |_| ok(json!([{ "id": ADA, "name": "Ada", "roles": [], "activity": "new video: https://youtu.be/abc!" }])))
        .start();
    fake.menu("copy", ADA);
    fake.finish("people.profile", ok(json!({ "id": ADA, "name": "Ada", "username": "ada", "created_ms": 1 })));
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "https://youtu.be/abc" }));

    fake.menu("copy", "999999999999999999");
    fake.finish("people.profile", ok(json!({ "id": "999999999999999999", "name": "Bo", "username": "bo", "created_ms": 1 })));
    assert!(fake.toasts.iter().any(|t| t.contains("Bo has no links")));
    fake.assert_clean();
}

#[test]
fn the_settings_page_has_groups() {
    let mut fake = ports_harness::Fake::new("copy-status-urls").start();
    fake.input(serde_json::json!({ "kind": "widget", "slot": "settings.page", "id": "#opened", "value": "", "subject": "" }));
    let page = fake.slots["settings.page"].to_string();
    for words in ["What to copy", "Copying", "connections", "settings_form"] {
        assert!(page.contains(words), "{words}: {page}");
    }
    fake.keep_drawings("copy-status-urls-page");
}
