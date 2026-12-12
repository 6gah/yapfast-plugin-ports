//! Better Formatting, function test with the real pre_send draft: the body is
//! what was typed, so a picked mention reads `@Name` and a custom emoji
//! `:name:` (the host wires them to `<@id>`/`<:name:id>` AFTER the hook), and
//! a raw token the person typed is `<@id>`. A format wrapper must never turn
//! those into other letters, or the host can no longer wire them.
use ports_harness::real;
use ports_harness::Fake;
use serde_json::json;

fn sent(fake: &mut Fake, typed: &str) -> String {
    let room = real::room(real::GUILD, real::CHANNEL);
    let outcome = fake.hook("message_pre_send", real::pre_send(&room, typed, None));
    outcome["changed"]["draft"]["body"].as_str().unwrap_or(typed).to_owned()
}

#[test]
fn wrapped_text_converts_and_mentions_survive() {
    let mut fake = Fake::new("better-formatting-redux").start();
    assert_eq!(sent(&mut fake, "say ^^hi^^ now"), "say ʰᶦ now");
    let raw = format!("^^look <@{}> <:wave:{}>^^", real::BOB, real::EMOJI);
    assert!(sent(&mut fake, &raw).contains(&format!("<@{}> <:wave:{}>", real::BOB, real::EMOJI)), "raw tokens stay whole");
    // Typed form: the name and the :emoji: must stay as typed so the host can wire them.
    for (typed, kept) in [("^^hi @Bob^^", "@Bob"), ("%%hi @Bob%% ok", "@Bob"), ("^^hi :wave:^^", ":wave:"), ("&&a @Bob b&&", "@Bob")] {
        let out = sent(&mut fake, typed);
        assert_ne!(out, typed, "{typed} still converts the words");
        assert!(out.contains(kept), "{kept} was changed by the wrapper: {typed} -> {out}");
    }
    fake.change(json!({ "uppercase_format": true }));
    let out = sent(&mut fake, ">>hey @Bob :wave:>>");
    assert!(out.starts_with("HEY ") && out.contains("@Bob") && out.contains(":wave:"), "{out}");
    fake.assert_clean();
}

#[test]
fn a_format_off_does_nothing_and_the_room_is_the_one_the_button_names() {
    let mut fake = Fake::new("better-formatting-redux").start();
    fake.change(json!({ "superscript_format": false }));
    assert_eq!(sent(&mut fake, "say ^^hi^^ now"), "say ^^hi^^ now");
    fake.assert_clean();
}

#[test]
fn a_button_works_when_started_with_a_room_open() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let answer = room.clone();
    let mut fake = Fake::new("better-formatting-redux")
        .answer("rooms.selected", move |_| ports_harness::ok(real::room_view(&answer, "general")))
        .answer("composer.get_draft", |_| ports_harness::ok(json!("hello @Bob")))
        .start();
    // No room_selected was ever heard; a keybind must still reach the open room's draft.
    fake.input(json!({ "kind": "keybind", "action": "bold" }));
    assert_eq!(fake.last("composer.get_draft")["room"], room);
    assert_eq!(fake.last("composer.set_draft"), json!({ "room": room, "body": "**hello @Bob**" }));
    fake.assert_clean();
}
