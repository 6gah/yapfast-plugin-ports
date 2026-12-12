//! Ingtoninator on the wire: the typed draft holds `@Name` and `:name:` (the host turns them
//! into `<@id>` / `<:name:id>` after the hook), so a name or emoji word must never be changed.
use ports_harness::real::{self};
use ports_harness::Fake;
use serde_json::json;

fn sent(fake: &mut Fake, typed: &str) -> String {
    let room = real::room(real::GUILD, real::CHANNEL);
    let out = fake.hook("message_pre_send", real::pre_send(&room, typed, None));
    out["changed"]["draft"]["body"].as_str().map_or_else(|| typed.to_owned(), str::to_owned)
}

fn start(words: i64) -> Fake {
    Fake::new("ingtoninator").setting("words", json!(words)).setting("is_enabled", json!(true)).start()
}

#[test]
fn a_typed_mention_or_emoji_name_is_never_changed() {
    let mut fake = start(30);
    let body = sent(&mut fake, "hello @Marcus look at :cat: and <@1206166457415639041> https://x.test/dog #general");
    assert!(body.contains("@Marcus ") && !body.contains("Marcusington"), "{body}");
    assert!(body.contains(":cat:") && !body.contains("catington"), "{body}");
    assert!(body.contains("#general") && !body.contains("generalington"), "{body}");
    assert!(body.contains("<@1206166457415639041>") && body.contains("https://x.test/dog "), "{body}");
    assert!(body.contains("lookington"), "plain words still change: {body}");
}

#[test]
fn the_suffix_words_and_switch_settings_change_the_wire() {
    let mut fake = start(1);
    let body = sent(&mut fake, "dog cat");
    assert_eq!(body.matches("ington").count(), 1, "{body}");
    fake.change(json!({ "suffix": "ly", "words": 30 }));
    let body = sent(&mut fake, "dog cat");
    assert_eq!(body, "dogly catly");
    fake.change(json!({ "skip_code": false }));
    assert!(sent(&mut fake, "`cat`").contains("catly"));
    fake.click("composer", "toggle", "");
    assert_eq!(sent(&mut fake, "dog cat"), "dog cat", "off: nothing changes");
}
