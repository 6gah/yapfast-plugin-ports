//! who-reacted in the helper: a message with reactions is looked up once (reactions, then who, a quarter second apart),
//! then drawn as a card of emoji, avatars and "+N"; a reaction change looks it up again; the settings change the card.
use ports_harness::{Fake, ok, person};
use serde_json::{Value, json};

const ROOM: &str = "discord:1400000000000000001:1400000000000000002";
const MSG: &str = "d:1400000000000000050";

fn people() -> Vec<Value> {
    (1..=7).map(|n| person(&format!("14000000000000001{n:02}"), &format!("Person{n}"), Some(&format!("https://cdn.discordapp.com/avatars/{n}/a.png")))).collect()
}

fn start(settings: &[(&str, Value)]) -> Fake {
    let mut builder = Fake::new("who-reacted")
        .answer("discord.reactors", |_| ok(json!([{ "emoji": "🔥", "key": "🔥", "count": 9, "me": false }])))
        .answer("people.blocked", |_| ok(json!([{ "id": "1400000000000000102", "name": "Person2" }])))
        .reactors(people());
    for (key, value) in settings {
        builder = builder.setting(key, value.clone());
    }
    builder.start()
}

fn look(fake: &mut Fake) -> Value {
    fake.decorate(ROOM, MSG, "1400000000000000009", "hi", false)
}

/// First sight asks; the two jobs run on the pump's ticks.
fn fill(fake: &mut Fake) -> Value {
    assert!(look(fake).is_null(), "nothing is drawn before the answers");
    fake.tick("pump");
    fake.tick("pump");
    look(fake)
}

#[test]
fn starts_quiet() {
    let fake = start(&[]);
    fake.assert_clean();
}

#[test]
fn a_reaction_is_drawn_with_avatars_and_the_rest() {
    let mut fake = start(&[]);
    let card = fill(&mut fake).to_string();
    assert!(card.contains("🔥") && card.contains("Person1") && card.contains("https://cdn.discordapp.com/avatars/1/a.png"), "{card}");
    assert!(!card.contains("Person2"), "a blocked person is left out: {card}");
    assert!(card.contains("+4"), "9 reacted, 5 drawn: {card}");
    fake.assert_clean();
}

#[test]
fn settings_change_the_card() {
    let mut fake = start(&[("avatars", json!(2)), ("hide_blocked", json!(false)), ("show_count", json!(false))]);
    let card = fill(&mut fake).to_string();
    assert!(card.contains("Person2") && !card.contains("Person3") && !card.contains('+'), "{card}");
}

#[test]
fn a_message_with_too_many_reactions_gets_nothing() {
    let mut fake = Fake::new("who-reacted")
        .setting("most_reactions", json!(1))
        .answer("discord.reactors", |_| ok(json!([{ "emoji": "🔥", "key": "🔥", "count": 2 }, { "emoji": "👍", "key": "👍", "count": 1 }])))
        .reactors(people())
        .start();
    assert!(fill(&mut fake).is_null());
}

#[test]
fn a_reaction_change_asks_again() {
    let mut fake = start(&[]);
    fill(&mut fake);
    fake.clear();
    fake.event("reaction_add", Some(ROOM), None, false, json!({ "message": MSG, "key": "🔥", "emoji": "🔥", "person": "1400000000000000111" }));
    assert!(look(&mut fake).is_null(), "forgotten until looked up again");
    fake.tick("pump");
    assert!(!fake.called_with("discord.reactors").is_empty());
}
