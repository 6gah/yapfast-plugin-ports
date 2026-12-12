//! Copy Emoji Markdown with the real host's shapes: an emoji's menu target is
//! `name:id` (and its input carries the emoji, with whether it moves), and a
//! message's `body_raw` has its custom emoji as `<:name:id>`. What is copied is
//! Discord's `<:name:id>`.
use ports_harness::real::{self, Part::*};
use ports_harness::{Fake, ok};
use serde_json::json;

const SECOND_EMOJI: &str = "1500000000000000077";

fn fake() -> ports_harness::Builder {
    Fake::new("copy-emoji-markdown")
}

fn custom(fake: &mut Fake, name: &str, id: &str, animated: bool) {
    fake.menu_with("reaction", &real::menu_emoji(name, Some(id)), None, Some(real::menu_emoji_input(name, id, animated)));
}

#[test]
fn a_custom_emoji_is_copied_as_discords_markdown() {
    let mut fake = fake().start();
    custom(&mut fake, "wave", real::EMOJI, false);
    assert_eq!(fake.last("clipboard.write")["text"], format!("<:wave:{}>", real::EMOJI));
    // Animated, as the menu input says.
    custom(&mut fake, "party", SECOND_EMOJI, true);
    assert_eq!(fake.last("clipboard.write")["text"], format!("<a:party:{SECOND_EMOJI}>"));
    // A unicode emoji is the character (Copy Unicode is on by default).
    fake.menu("reaction", &real::menu_emoji("👍", None));
    assert_eq!(fake.last("clipboard.write")["text"], "👍");
    fake.change(json!({ "copy_unicode": false }));
    fake.menu("reaction", "👍");
    assert_eq!(fake.last("clipboard.write")["text"], ":thumbsup:");
    // Formats.
    fake.change(json!({ "format": "url" }));
    custom(&mut fake, "wave", real::EMOJI, false);
    assert_eq!(fake.last("clipboard.write")["text"], format!("https://cdn.discordapp.com/emojis/{}.png?size=48", real::EMOJI));
    assert!(fake.called_with("servers.details").is_empty(), "no server's emoji list is read for an id the host gave");
}

#[test]
fn a_message_on_screen_gives_its_custom_emoji_from_its_discord_text() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let shown = real::timeline_message(&room, &real::message_id(real::MESSAGE), real::ALICE, "Alice", &[Text("hi "), Emoji { name: "wave", id: real::EMOJI, animated: false }]);
    assert_eq!(shown["body"], "hi :wave:");
    let mut fake = fake().answer("messages.get", move |_| ok(shown.clone())).room_open(&room).start();
    fake.menu("message", &real::menu_message(real::MESSAGE));
    assert_eq!(fake.last("clipboard.write")["text"], format!("<:wave:{}>", real::EMOJI));
}

#[test]
fn a_message_with_two_servers_emoji_and_a_standard_one_offers_a_list() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let shown = real::timeline_message(&room, &real::message_id(real::MESSAGE), real::ALICE, "Alice",
        &[Emoji { name: "wave", id: real::EMOJI, animated: false }, Text(" "), Emoji { name: "party", id: SECOND_EMOJI, animated: true }, Text(" 👍 12:30:45")]);
    let mut fake = fake().answer("messages.get", move |_| ok(shown.clone())).room_open(&room).start();
    fake.menu("message", &real::menu_message(real::MESSAGE));
    let dialog = fake.slots["dialog"].to_string();
    assert!(dialog.contains(&format!("<:wave:{}>", real::EMOJI)) && dialog.contains(&format!("<a:party:{SECOND_EMOJI}>")) && dialog.contains("👍"), "{dialog}");
    fake.click("dialog", "copy.all", "");
    assert_eq!(fake.last("clipboard.write")["text"], format!("<:wave:{}> <a:party:{SECOND_EMOJI}> 👍", real::EMOJI));
}
