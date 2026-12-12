//! Talk In Reverse on the wire: what the composer holds is what was typed
//! (`@Name` for a picked mention, `:name:` for a custom emoji), and those, raw
//! Discord tags, links and code must reach Discord readable, not backwards.
use ports_harness::Fake;
use ports_harness::real::{self, Part::*};
use serde_json::json;

/// "Keep Code And Links" (which says it also keeps mentions) on.
fn on(mode: &str) -> Fake {
    let mut fake = Fake::new("talk-in-reverse").setting("mode", json!(mode)).setting("keep", json!(true)).start();
    fake.click("composer", "toggle", "");
    fake
}

fn sent(fake: &mut Fake, typed: &str) -> String {
    let room = real::room(real::GUILD, real::CHANNEL);
    let out = fake.hook("message_pre_send", real::pre_send(&room, typed, None));
    out["changed"]["draft"]["body"].as_str().map_or_else(|| typed.to_owned(), str::to_owned)
}

#[test]
fn typed_mentions_and_emoji_survive_every_mode() {
    let typed = "hey @Bob look :wave: now";
    assert_eq!(sent(&mut on("each_word"), typed), "yeh @Bob kool :wave: won");
    assert_eq!(sent(&mut on("words"), typed), "now @Bob look :wave: hey");
    assert_eq!(sent(&mut on("letters"), typed), "won :wave: kool @Bob yeh");
}

#[test]
fn raw_discord_tags_links_and_code_survive() {
    let raw = real::raw_text(&[User { id: real::BOB, name: "Bob" }, Text(" "), Role { id: real::ROLE, name: "Mods" }, Text(" "), Channel { id: real::CHANNEL, name: "c" }, Text(" "), Emoji { name: "wave", id: real::EMOJI, animated: true }, Text(" "), Time { unix: 1_767_225_600, style: "R", shown: "x" }]);
    let typed = format!("abc {raw} https://discord.com/channels/1/2/3 `code` def");
    let body = sent(&mut on("each_word"), &typed);
    assert_eq!(body, typed.replace("abc", "cba").replace("def", "fed"));
    // Off: nothing changes. The switch off again too.
    let mut fake = Fake::new("talk-in-reverse").start();
    assert_eq!(sent(&mut fake, "hello"), "hello");
    fake.click("composer", "toggle", "");
    assert_eq!(sent(&mut fake, "hello"), "olleh");
    fake.click("composer", "toggle", "");
    assert_eq!(sent(&mut fake, "hello"), "hello");
}

#[test]
fn without_keep_it_is_the_originals_everything_backwards() {
    let mut fake = Fake::new("talk-in-reverse").start();
    fake.click("composer", "toggle", "");
    assert_eq!(sent(&mut fake, "hi @Bob"), "boB@ ih");
}
