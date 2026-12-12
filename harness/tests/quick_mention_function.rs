//! Quick Mention with the shapes the real host hands it: the text that lands
//! in the composer is Discord's `<@snowflake>`, from either author id shape.
use ports_harness::real::{self, Part::*};
use ports_harness::{Fake, ok};
use serde_json::json;

#[test]
fn a_message_on_screen_names_its_author_bare() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let shown = real::timeline_message(&room, &real::message_id(real::MESSAGE), real::ALICE, "Alice", &[Text("hi")]);
    assert_eq!(shown["author"]["id"], real::ALICE, "the timeline names a person by the bare id too");
    let history = shown.clone();
    let mut fake = Fake::new("quick-mention")
        .answer("messages.history", move |_| ok(json!([history.clone()])))
        .start();
    fake.event("room_selected", Some(&room), None, true, json!({}));
    fake.menu("mention", &real::menu_message(real::MESSAGE));
    assert_eq!(fake.last("composer.insert"), json!({ "room": room, "text": format!("<@{}> ", real::ALICE) }));
}

#[test]
fn a_live_message_names_its_author_bare() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let live = real::message(&room, real::MESSAGE, real::ALICE, "Alice", &[Text("hi")]);
    let mut fake = Fake::new("quick-mention").start();
    fake.event("room_selected", Some(&room), None, true, json!({}));
    fake.event("message_create", Some(&room), Some(real::ALICE), false, live);
    fake.click("message.actions", "mention", &real::message_id(real::MESSAGE));
    assert_eq!(fake.last("composer.insert")["text"], format!("<@{}> ", real::ALICE));
}

#[test]
fn not_on_screen_it_asks_and_the_quote_format_ends_in_the_mention() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let shown = real::timeline_message(&room, &real::message_id(real::MESSAGE), real::BOB, "Bob", &[Text("one\ntwo")]);
    let mut fake = Fake::new("quick-mention")
        .setting("format", json!("quote"))
        .setting("space", json!(false))
        .answer("messages.get", move |_| ok(shown.clone()))
        .start();
    fake.event("room_selected", Some(&room), None, true, json!({}));
    fake.menu("mention", &real::menu_message(real::MESSAGE));
    assert_eq!(fake.last("messages.get")["message"], real::message_id(real::MESSAGE));
    assert_eq!(fake.last("composer.insert")["text"], format!("> one\n> two\n<@{}>", real::BOB));
    for insert in fake.called_with("composer.insert") {
        assert!(!insert["text"].as_str().unwrap().contains("discord:"), "{insert}");
    }
}

#[test]
fn a_reply_starts_with_the_item_id_and_own_messages_are_skipped() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let mine = real::timeline_message(&room, &real::message_id(real::MESSAGE), real::ME, "Me", &[Text("x")]);
    let mut fake = Fake::new("quick-mention")
        .setting("reply", json!(true))
        .answer("messages.get", move |_| ok(mine.clone()))
        .start();
    fake.event("room_selected", Some(&room), None, true, json!({}));
    fake.menu("mention", &real::menu_message(real::MESSAGE));
    assert!(fake.called_with("composer.insert").is_empty(), "skip_self is on");
    fake.change(json!({ "skip_self": false }));
    fake.menu("mention", &real::menu_message(real::MESSAGE));
    assert_eq!(fake.last("discord.start_reply"), json!({ "room": room, "message": real::message_id(real::MESSAGE) }));
    assert_eq!(fake.last("composer.insert")["text"], format!("<@{}> ", real::ME));
}

#[test]
fn a_quote_starts_its_own_line_when_the_draft_has_text() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let shown = real::timeline_message(&room, &real::message_id(real::MESSAGE), real::BOB, "Bob", &[Text("one")]);
    for (draft, want) in [("", "> one\n<@"), ("hello", "\n> one\n<@"), ("hello\n", "> one\n<@")] {
        let shown = shown.clone();
        let draft = draft.to_owned();
        let mut fake = Fake::new("quick-mention")
            .setting("format", json!("quote"))
            .answer("messages.get", move |_| ok(shown.clone()))
            .answer("composer.get_draft", move |_| ok(json!(draft.clone())))
            .start();
        fake.event("room_selected", Some(&room), None, true, json!({}));
        fake.menu("mention", &real::menu_message(real::MESSAGE));
        let text = fake.last("composer.insert")["text"].as_str().unwrap().to_owned();
        assert!(text.starts_with(want), "{text:?}");
        assert_eq!(fake.last("composer.get_draft")["room"], room);
    }
}
