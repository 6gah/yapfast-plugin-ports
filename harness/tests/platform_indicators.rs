//! Platform Indicators in the helper: where someone is signed in (people.platforms, answered later) becomes a badge
//! on the author line, one badge in the member list and a mark on the friends page, as the switches say.
use ports_harness::real::{ALICE, BOB};
use ports_harness::{Fake, ok, pending};
use serde_json::{Value, json};

const ROOM: &str = "discord:1:2";

fn answer(payload: &Value) -> Value {
    let people = payload["people"].as_array().cloned().unwrap_or_default();
    ok(Value::Array(
        people
            .iter()
            .map(|id| {
                let platforms = match id.as_str() {
                    Some(id) if id == ALICE => json!({ "desktop": "online", "mobile": "idle" }),
                    Some(id) if id == BOB => json!({ "web": "dnd" }),
                    _ => json!({}),
                };
                json!({ "id": id, "platforms": platforms })
            })
            .collect(),
    ))
}

fn builder() -> ports_harness::Builder {
    Fake::new("platform-indicators").answer("people.platforms", answer).answer("people.friends", |_| ok(json!([{ "id": ALICE, "name": "Alice" }, { "id": BOB, "name": "Bob" }])))
}

fn texts(decoration: &Value) -> Vec<String> {
    decoration["author"].as_array().map(|list| list.iter().map(|badge| badge["text"].as_str().unwrap_or_default().to_owned()).collect()).unwrap_or_default()
}

#[test]
fn an_author_gets_one_badge_per_platform_in_the_status_tone() {
    let mut fake = builder().start();
    let decoration = fake.decorate(ROOM, "d:1", ALICE, "hi", false);
    assert_eq!(texts(&decoration), ["Desktop", "Mobile"], "{decoration}");
    assert_eq!(decoration["author"][0]["tone"], "success");
    assert_eq!(decoration["author"][1]["tone"], "warning");
    assert!(decoration["author"][1]["tooltip"].as_str().unwrap().contains("Mobile (idle)"));
    assert!(fake.called_with("people.platforms").iter().any(|call| call["people"].as_array().is_some_and(|people| people.contains(&json!(ALICE)))));
    fake.keep_drawings("platform-indicators");
    fake.assert_clean();
}

#[test]
fn the_member_list_gets_one_joined_badge() {
    let mut fake = builder().start();
    let badge = fake.member(ALICE, "Alice", false, &[]);
    assert_eq!(badge["text"], "PC Mob", "{badge}");
    assert_eq!(badge["tone"], "success");
    let web = fake.member(BOB, "Bob", false, &[]);
    assert_eq!(web["icon"], "globe");
    fake.keep_drawings("platform-indicators");
    fake.assert_clean();
}

#[test]
fn a_late_answer_draws_the_row_again() {
    let mut fake = Fake::new("platform-indicators").answer("people.platforms", |_| pending("p")).start();
    assert!(texts(&fake.decorate(ROOM, "d:1", ALICE, "hi", false)).is_empty(), "nothing yet");
    fake.clear();
    fake.finish("people.platforms", answer(&json!({ "people": [ALICE] })));
    assert!(fake.methods().contains(&"ui.redecorate".to_owned()), "{:?}", fake.methods());
    assert!(fake.methods().contains(&"ui.redecorate_members".to_owned()));
    fake.keep_drawings("platform-indicators");
    fake.assert_clean();
}

#[test]
fn switches_hide_platforms_surfaces_and_bots() {
    let mut fake = builder().setting("show_mobile", json!(false)).start();
    assert_eq!(texts(&fake.decorate(ROOM, "d:1", ALICE, "hi", false)), ["Desktop"]);
    let mut fake = builder().setting("messages", json!(false)).setting("list", json!(false)).start();
    assert!(fake.decorate(ROOM, "d:1", ALICE, "hi", false).get("author").is_none());
    assert!(fake.member(ALICE, "Alice", false, &[]).is_null());
    let mut fake = builder().start();
    assert!(fake.member(ALICE, "Alice", true, &[]).is_null(), "bots are left out by default");
    let mut fake = builder().setting("show_bots", json!(true)).start();
    assert!(!fake.member(ALICE, "Alice", true, &[]).is_null());
}

#[test]
fn the_icon_style_is_an_icon_alone_for_web() {
    let mut fake = builder().setting("style", json!("icons")).start();
    let decoration = fake.decorate(ROOM, "d:1", BOB, "hi", false);
    assert_eq!(decoration["author"][0]["icon"], "globe", "{decoration}");
    assert!(decoration["author"][0]["text"].as_str().is_none_or(str::is_empty));
}

#[test]
fn friends_are_marked_on_the_friends_page() {
    let fake = builder().start();
    let mark = fake.place("friend", ALICE).cloned().expect("alice is marked");
    assert_eq!(mark["badges"][0]["text"], "PC Mob", "{mark}");
    assert!(mark["tooltip"].as_str().unwrap().contains("Desktop (online)"));
    assert!(fake.place("friend", BOB).is_some());
    fake.assert_clean();
}

#[test]
fn the_friends_switch_takes_the_marks_back() {
    let mut fake = builder().start();
    assert!(fake.place("friend", ALICE).is_some());
    fake.change(json!({ "friends": false }));
    assert!(fake.place("friend", ALICE).is_none());
    fake.assert_clean();
}

#[test]
fn a_presence_change_asks_again() {
    let mut fake = builder().start();
    fake.decorate(ROOM, "d:1", ALICE, "hi", false);
    fake.clear();
    fake.event("presence", None, Some(ALICE), false, json!({ "person": ALICE, "name": "Alice", "presence": "idle", "friend": true }));
    assert_eq!(fake.called_with("people.platforms").len(), 1);
    fake.keep_drawings("platform-indicators");
    fake.assert_clean();
}
