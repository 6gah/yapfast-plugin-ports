//! random-voice in the real plugin helper: starts clean with its settings read.
use ports_harness::{Fake, denied, ok, pending};
use serde_json::{Value, json};

#[test]
fn starts_clean() {
    let fake = Fake::new("random-voice").start();
    fake.assert_clean();
}

const ROOM: &str = "discord:1:9";

/// A voice channel with four people in it, which the default filters find.
fn rooms() -> Value {
    let people: Vec<Value> = (1..=4).map(|n| json!({ "id": format!("discord:{n}"), "name": format!("P{n}") })).collect();
    json!([{ "room": ROOM, "name": "Lounge", "kind": "voice", "voice": people }])
}

/// `voice.state`: no call at first, then the joined channel, connected.
fn calls() -> impl FnMut(&Value) -> Value {
    let mut asked = 0;
    move |_| {
        asked += 1;
        if asked == 1 { ok(json!({ "room": null, "people": [] })) } else { ok(json!({ "room": ROOM, "phase": "connected", "people": [] })) }
    }
}

/// The window answers a join late when it is busy. 1.1.2 read that as a refusal ("Couldn't
/// join: Pending") and skipped what comes after a join; it is finished when the answer comes.
#[test]
fn a_join_answered_later_is_finished_when_it_comes() {
    let mut fake = Fake::new("random-voice")
        .setting("notify_join", json!(true))
        .answer("voice.state", calls())
        .answer("rooms.list", |_| ok(rooms()))
        .answer("voice.join", |_| pending("join"))
        .start();
    fake.click("account.panel", "random", "");
    assert_eq!(fake.waiting("voice.join").len(), 1);
    assert!(fake.toasts.is_empty(), "nothing said before the answer: {:?}", fake.toasts);
    fake.finish("voice.join", ok(json!(true)));
    assert_eq!(fake.toasts, vec!["Joining a random voice channel".to_owned()]);
    fake.assert_clean();
}

#[test]
fn a_join_refused_later_says_why() {
    let mut fake = Fake::new("random-voice").answer("voice.state", calls()).answer("rooms.list", |_| ok(rooms())).answer("voice.join", |_| pending("join")).start();
    fake.click("account.panel", "random", "");
    fake.finish("voice.join", denied("the channel is full"));
    assert_eq!(fake.toasts, vec!["Couldn't join: the channel is full".to_owned()]);
}

/// Auto camera and Auto stream: the first camera and the first share ask the person, so their
/// answers come late; a refusal then says why instead of nothing.
#[test]
fn a_camera_and_a_share_answered_later_say_a_refusal() {
    let mut fake = Fake::new("random-voice")
        .setting("auto_camera", json!(true))
        .setting("auto_stream", json!(true))
        .answer("voice.state", calls())
        .answer("rooms.list", |_| ok(rooms()))
        .answer("voice.join", |_| ok(json!(true)))
        .answer("voice.set_camera", |_| pending("camera"))
        .answer("voice.go_live", |_| pending("share"))
        .start();
    fake.click("account.panel", "random", "");
    fake.tick("after");
    assert_eq!(fake.waiting("voice.set_camera"), vec![json!({ "on": true })]);
    assert_eq!(fake.waiting("voice.go_live").len(), 1);
    fake.finish("voice.set_camera", ok(json!(true)));
    fake.finish("voice.go_live", denied("you said no"));
    assert_eq!(fake.toasts, vec!["Couldn't go live: you said no".to_owned()]);
}
