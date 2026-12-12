//! Animalese, function test with the real host's live message shape: raw Discord
//! text (`<@id>`, `<:e:id>`, `<t:..>`) reaches the plugin and is babbled as the
//! original babbles `message.content`: digits and marks are silent, the
//! letters of an emoji's name are said.
use ports_harness::real::{self, Part::*};
use ports_harness::Fake;
use serde_json::json;

fn room() -> String {
    real::room(real::GUILD, real::CHANNEL)
}

fn sound(fake: &mut Fake, parts: &[real::Part], author: &str, bot: bool) -> Option<String> {
    fake.clear();
    let room = room();
    let mut view = real::message(&room, real::MESSAGE, author, "Alice", parts);
    view["author"]["bot"] = json!(bot);
    fake.event("message_create", Some(&room), Some(author), author == real::ME, view);
    fake.called_with("audio.play").pop().map(|call| call["sound_base64"].as_str().unwrap().to_owned())
}

#[test]
fn raw_text_is_babbled_as_the_original_reads_it() {
    let mut fake = Fake::new("animalese").setting("max_length", json!(300)).start();
    fake.event("room_selected", Some(&room()), None, true, json!({}));
    let plain = sound(&mut fake, &[Text("hello there")], real::ALICE, false).expect("babble");
    // A mention, a channel and a role are digits and marks: nothing is added.
    let raw = [
        Text("hello "),
        User { id: real::BOB, name: "Bob" },
        Text(" "),
        Channel { id: real::CHANNEL, name: "general" },
        Text(" "),
        Role { id: real::ROLE, name: "mods" },
        Text(" there"),
    ];
    assert_eq!(sound(&mut fake, &raw, real::ALICE, false).expect("babble").len(), plain.len(), "ids add no letters");
    // An emoji's name is letters in Discord's text, so the original says it.
    let emoji = [Text("hello "), Emoji { name: "wave", id: real::EMOJI, animated: false }, Text(" there")];
    assert!(sound(&mut fake, &emoji, real::ALICE, false).expect("babble").len() > plain.len());
    fake.assert_clean();
}

#[test]
fn settings_change_what_plays_on_a_live_message() {
    let mut fake = Fake::new("animalese").setting("volume", json!(40)).start();
    fake.event("room_selected", Some(&room()), None, true, json!({}));
    assert!(sound(&mut fake, &[Text("hi")], real::ALICE, false).is_some());
    assert_eq!(fake.last("audio.play")["volume"], 100, "the volume is the samples' gain, as the original's gain node");
    // Another room is skipped; a bot always; own only when asked.
    let other = real::room(real::GUILD, real::THREAD);
    let view = real::message(&other, real::MESSAGE, real::ALICE, "Alice", &[Text("hi")]);
    fake.clear();
    fake.event("message_create", Some(&other), Some(real::ALICE), false, view);
    assert!(fake.called_with("audio.play").is_empty());
    assert!(sound(&mut fake, &[Text("beep")], real::BOB, true).is_none());
    fake.change(json!({ "own": false }));
    assert!(sound(&mut fake, &[Text("mine")], real::ME, false).is_none(), "own flag comes from the envelope");
    fake.change(json!({ "own": true }));
    assert!(sound(&mut fake, &[Text("mine")], real::ME, false).is_some());
    // The DM room shape.
    let dm = real::dm_room(real::DM_CHANNEL);
    fake.event("room_selected", Some(&dm), None, true, json!({}));
    fake.clear();
    fake.event("message_create", Some(&dm), Some(real::BOB), false, real::message(&dm, real::MESSAGE, real::BOB, "Bob", &[Text("yo")]));
    assert_eq!(fake.called_with("audio.play").len(), 1, "a DM room counts as the open room");
    fake.assert_clean();
}

#[test]
fn started_with_a_room_already_open_it_still_babbles_there() {
    let open = room();
    let answer = open.clone();
    let mut fake = Fake::new("animalese").answer("rooms.selected", move |_| ports_harness::ok(real::room_view(&answer, "general"))).start();
    // No room_selected was ever heard.
    assert!(sound(&mut fake, &[Text("hello")], real::ALICE, false).is_some());
    fake.assert_clean();
}
