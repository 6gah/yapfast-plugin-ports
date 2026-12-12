//! Polish Wording, function pass: the pre_send draft is what was typed (`@Name`, `:emoji:`),
//! which the host wires to `<@id>` / `<:name:id>` after the hook. The polish must not touch a
//! typed mention or emoji (a capital or an apostrophe or a full stop would stop it matching).
use ports_harness::{Fake, real};
use serde_json::json;

fn room() -> String {
    real::room(real::GUILD, real::CHANNEL)
}

fn polished(fake: &mut Fake, typed: &str) -> String {
    let out = fake.hook("message_pre_send", real::pre_send(&room(), typed, None));
    out["changed"]["draft"]["body"].as_str().map_or_else(|| typed.to_owned(), str::to_owned)
}

#[test]
fn text_is_polished_but_a_typed_mention_and_emoji_are_not() {
    let mut fake = Fake::new("polish-wording").setting("capitals", json!(true)).setting("punctuate", json!(true)).start();
    assert_eq!(polished(&mut fake, "i dont know"), "I don't know.");
    assert_eq!(polished(&mut fake, "@bob what is up"), "@bob what is up.", "a typed name keeps its case");
    assert_eq!(polished(&mut fake, "hello @bob"), "Hello @bob", "no full stop after a typed name");
    assert_eq!(polished(&mut fake, "thanks :wave:"), "Thanks :wave:");
    assert_eq!(polished(&mut fake, "see <@1206166457415639041> its fine"), "See <@1206166457415639041> its fine.");
    assert_eq!(polished(&mut fake, "go to https://example.com/dont"), "Go to https://example.com/dont");
    assert_eq!(polished(&mut fake, "```\ndont\n```"), "```\ndont\n```");
    fake.assert_clean();
}

#[test]
fn settings_switch_the_polish() {
    let mut fake = Fake::new("polish-wording").start();
    assert_eq!(polished(&mut fake, "i dont care"), "i don't care", "apostrophes only by default");
    fake.change(json!({ "expand": true, "capitals": true, "blocked": "lol" }));
    assert_eq!(polished(&mut fake, "dont go. lol ok"), "Do not go. lol ok");
    fake.change(json!({ "off": true }));
    assert_eq!(polished(&mut fake, "i dont care"), "i dont care");
    fake.change(json!({ "off": false, "apostrophes": false, "expand": false, "capitals": false }));
    assert_eq!(polished(&mut fake, "i dont care"), "i dont care");
}
