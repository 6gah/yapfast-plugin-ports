//! Message Peek in the helper: a DM's last message (asked at start, then as it arrives) becomes the words under its name and
//! a how-long-ago badge (ui.mark_row line + badge); muted DMs and old messages follow their switches.
use ports_harness::real::{ALICE, DM_CHANNEL};
use ports_harness::{Fake, ok};
use serde_json::{Value, json};

fn dm() -> String {
    format!("discord:@me:{DM_CHANNEL}")
}

fn builder(muted: bool) -> ports_harness::Builder {
    let room = dm();
    let at = ports_harness::real::AT;
    Fake::new("message-peek")
        .answer("rooms.list", move |_| ok(json!([{ "id": room, "name": "Ann", "dm": true, "muted": muted }, { "id": "discord:1:2", "name": "general" }])))
        .answer("messages.history", move |_| ok(json!([{ "id": "d:5", "body": "see you at 8", "at": at, "author": { "id": ALICE, "name": "Ann", "display_name": "Ann", "own": false } }])))
}

fn mark(fake: &Fake) -> Option<Value> {
    fake.called_with("ui.mark_row").into_iter().rfind(|mark| mark["room"] == json!(dm()))
}

#[test]
fn the_last_message_asked_at_start_is_the_line_with_its_age() {
    let fake = builder(false).start();
    assert_eq!(fake.last("messages.history")["limit"], json!(1));
    let mark = mark(&fake).expect("the DM is marked");
    assert_eq!(mark["line"], "Ann: see you at 8", "{mark}");
    assert!(mark["badges"][0]["text"].as_str().is_some_and(|text| text.ends_with('m') || text.ends_with('h') || text.ends_with('d') || text.ends_with("mo") || text.ends_with('y')), "{mark}");
    assert!(fake.called_with("ui.mark_row").iter().all(|m| m["room"] != json!("discord:1:2")), "a channel is not a DM");
    fake.keep_drawings("message-peek");
    fake.assert_clean();
}

#[test]
fn a_new_message_replaces_the_line_and_your_own_says_you() {
    let mut fake = builder(false).setting("fetch", json!(false)).start();
    assert!(mark(&fake).is_none(), "nothing known yet");
    let room = dm();
    let mut view = ports_harness::real::message(&room, ports_harness::real::MESSAGE, ALICE, "Ann", &[ports_harness::real::Part::Text("on my way")]);
    view["at"] = json!(ports_harness::real::AT);
    fake.event("message_create", Some(&room), Some(ALICE), false, view.clone());
    assert_eq!(mark(&fake).unwrap()["line"], "Ann: on my way");
    view["author"]["own"] = json!(true);
    fake.event("message_create", Some(&room), Some(ALICE), true, view);
    assert_eq!(mark(&fake).unwrap()["line"], "You: on my way");
    fake.keep_drawings("message-peek");
    fake.assert_clean();
}

#[test]
fn muted_dms_and_the_switches_leave_things_off() {
    let fake = builder(true).setting("hide_muted", json!(true)).start();
    assert!(mark(&fake).is_none());
    let fake = builder(false).setting("preview", json!(false)).start();
    assert!(mark(&fake).unwrap().get("line").is_none());
    let fake = builder(false).setting("time", json!(false)).start();
    assert!(mark(&fake).unwrap().get("badges").is_none());
}

#[test]
fn a_deleted_last_message_takes_the_line_away() {
    let mut fake = builder(false).start();
    let room = dm();
    fake.event("message_delete", Some(&room), None, false, json!({ "id": "d:5", "room": room }));
    assert!(fake.called_with("ui.clear_rows").iter().any(|call| call["room"] == json!(room)), "{:?}", fake.methods());
}
