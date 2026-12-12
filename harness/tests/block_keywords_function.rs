//! Block Keywords, function test with the real decorate request: `author` is
//! the display NAME, `message` is `d:<id>`, `body` is the RENDERED timeline text
//! (`@Name`, `:emoji:`, date text), `own` a flag.
use ports_harness::real::{self, Part::*};
use ports_harness::Fake;
use serde_json::json;

fn hidden(decoration: &serde_json::Value) -> bool {
    decoration["hide"] == json!(true)
}

#[test]
fn the_rendered_body_is_matched_and_ids_are_not() {
    let mut fake = Fake::new("block-keywords").setting("words", json!("spoiler, bob")).start();
    let room = real::room(real::GUILD, real::CHANNEL);
    let msg = real::message_id(real::MESSAGE);
    let body = real::shown_text(&[Text("big spoiler "), Emoji { name: "wave", id: real::EMOJI, animated: false }]);
    assert!(hidden(&fake.decorate(&room, &msg, "Alice", &body, false)));
    // A mention reads @Bob in the rendered body: the word list sees the name, as a reader does.
    let mention = real::shown_text(&[Text("hi "), User { id: real::BOB, name: "Bob" }]);
    assert!(hidden(&fake.decorate(&room, &msg, "Alice", &mention, false)));
    // Ids never match: a keyword made of digits of an id does nothing on a message whose body has no ids.
    fake.change(json!({ "words": "1206166457415639041" }));
    assert!(!hidden(&fake.decorate(&room, &msg, "Alice", &mention, false)));
    // Own messages by flag (an own message's decorate id is still d:<id>), by the setting.
    fake.change(json!({ "words": "spoiler", "own": false }));
    assert!(!hidden(&fake.decorate(&room, &msg, "Me", "a spoiler", true)));
    fake.change(json!({ "own": true }));
    assert!(hidden(&fake.decorate(&room, &msg, "Me", "a spoiler", true)));
    // The same words in a DM room.
    let dm = real::dm_room(real::DM_CHANNEL);
    assert!(hidden(&fake.decorate(&dm, &msg, "Bob", "a spoiler", false)));
    fake.assert_clean();
}
