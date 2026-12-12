//! Moyai, function pass: a live (raw) message or a reaction with a moyai plays `audio.play`;
//! the rules (open room, own, bots, blocked, focus) use the ids the real host sends.
use ports_harness::{Fake, ok, real, real::Part::*};
use serde_json::json;

/// The plugin, with the recording it downloads on the first boom answered.
fn moyai() -> ports_harness::Builder {
    Fake::new("moyai").answer("http.fetch", |request| {
        ok(json!({ "status": 200, "headers": [], "url": request["url"], "bytes": 4, "body_base64": "UklGRg==" }))
    })
}

fn room() -> String {
    real::room(real::GUILD, real::CHANNEL)
}

fn said(fake: &mut Fake, room: &str, author: &str, parts: &[real::Part]) {
    let view = real::message(room, real::MESSAGE, author, "Alice", parts);
    fake.event("message_create", Some(room), Some(author), author == real::ME, view);
}

fn booms(fake: &Fake) -> usize {
    fake.called_with("audio.play").len()
}

#[test]
fn a_moyai_in_the_open_room_plays_and_plain_text_does_not() {
    let mut fake = moyai().start();
    fake.event("room_selected", Some(&room()), None, false, real::room_view(&room(), "general"));
    said(&mut fake, &room(), real::ALICE, &[Text("nice 🗿")]);
    assert_eq!(fake.last("audio.play"), json!({ "sound_base64": "UklGRg==", "volume": 50 }));
    said(&mut fake, &room(), real::ALICE, &[Text("<:moyai:1500000000000000001>")]);
    assert_eq!(booms(&fake), 2, "a custom emoji named moyai counts");
    said(&mut fake, &room(), real::ALICE, &[Text("hello "), User { id: real::BOB, name: "Bob" }]);
    assert_eq!(booms(&fake), 2);
    fake.assert_clean();
}

#[test]
fn current_channel_only_works_when_the_room_was_never_announced() {
    let selected = room();
    let mut fake = moyai().answer("rooms.selected", move |_| ok(real::room_view(&selected, "general"))).start();
    said(&mut fake, &room(), real::ALICE, &[Text("🗿")]);
    assert_eq!(booms(&fake), 1, "no room_selected was ever sent");
    let other = real::room(real::GUILD, real::THREAD);
    said(&mut fake, &other, real::ALICE, &[Text("🗿")]);
    assert_eq!(booms(&fake), 1, "another room stays quiet");
    fake.change(json!({ "open_only": false }));
    said(&mut fake, &other, real::ALICE, &[Text("🗿")]);
    assert_eq!(booms(&fake), 2);
}

#[test]
fn reactions_use_the_key_and_emoji_the_host_sends() {
    let mut fake = moyai().start();
    fake.event("room_selected", Some(&room()), None, false, real::room_view(&room(), "general"));
    fake.event("reaction_add", Some(&room()), Some(real::ALICE), false, real::reaction_unicode(real::MESSAGE, "🗿", real::ALICE));
    assert_eq!(booms(&fake), 1);
    fake.event("reaction_add", Some(&room()), Some(real::ALICE), false, real::reaction(real::MESSAGE, "moyai", real::EMOJI, real::ALICE));
    assert_eq!(booms(&fake), 2, "custom :moyai: reaction");
    fake.event("reaction_add", Some(&room()), Some(real::ALICE), false, real::reaction_unicode(real::MESSAGE, "👍", real::ALICE));
    assert_eq!(booms(&fake), 2);
    fake.change(json!({ "reactions": false }));
    fake.event("reaction_add", Some(&room()), Some(real::ALICE), false, real::reaction_unicode(real::MESSAGE, "🗿", real::ALICE));
    assert_eq!(booms(&fake), 2);
}

#[test]
fn blocked_people_are_compared_bare_to_bare() {
    let mut fake = moyai().answer("people.blocked", |_| ok(json!([{ "id": real::BOB, "name": "Bob" }]))).start();
    fake.event("room_selected", Some(&room()), None, false, real::room_view(&room(), "general"));
    said(&mut fake, &room(), real::BOB, &[Text("🗿")]);
    assert_eq!(booms(&fake), 0, "blocked author (bare id in a live event)");
    fake.event("reaction_add", Some(&room()), Some(real::BOB), false, real::reaction_unicode(real::MESSAGE, "🗿", real::BOB));
    assert_eq!(booms(&fake), 0, "blocked reactor");
    said(&mut fake, &room(), real::ALICE, &[Text("🗿")]);
    assert_eq!(booms(&fake), 1);
    fake.change(json!({ "ignore_blocked": false }));
    said(&mut fake, &room(), real::BOB, &[Text("🗿")]);
    assert_eq!(booms(&fake), 2);
}

#[test]
fn own_bots_and_focus_settings_apply() {
    let mut fake = moyai().start();
    fake.event("room_selected", Some(&room()), None, false, real::room_view(&room(), "general"));
    said(&mut fake, &room(), real::ME, &[Text("🗿")]);
    assert_eq!(booms(&fake), 1, "own plays by default");
    fake.change(json!({ "own": false }));
    said(&mut fake, &room(), real::ME, &[Text("🗿")]);
    assert_eq!(booms(&fake), 1);
    let mut bot = real::message(&room(), real::MESSAGE, real::ALICE, "Bot", &[Text("🗿")]);
    bot["author"]["bot"] = json!(true);
    fake.event("message_create", Some(&room()), Some(real::ALICE), false, bot.clone());
    assert_eq!(booms(&fake), 1, "bots ignored");
    fake.change(json!({ "ignore_bots": false, "unfocused": false }));
    fake.event("app_focus", None, None, false, json!({ "focused": false }));
    fake.event("message_create", Some(&room()), Some(real::ALICE), false, bot.clone());
    assert_eq!(booms(&fake), 1, "unfocused off");
    fake.event("app_focus", None, None, false, json!({ "focused": true }));
    fake.event("message_create", Some(&room()), Some(real::ALICE), false, bot);
    assert_eq!(booms(&fake), 2);
}
