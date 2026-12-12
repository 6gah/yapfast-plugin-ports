//! Friendship Ranks, function pass. The real host asks `decorate` with the author's bare id
//! (and the display name beside it), the friends list and members hold BARE snowflakes, and
//! `profile_open` is bare.
use ports_harness::{Fake, ok, real, words};
use serde_json::json;

const BOB_SINCE: u64 = 1_704_067_200_000; // two years before the harness clock

fn fake(extra: &[(&str, serde_json::Value)]) -> Fake {
    let mut builder = Fake::new("friendship-ranks")
        .answer("people.friends", |_| ok(json!([
            { "id": real::ALICE, "name": "Alice", "avatar": "", "since": BOB_SINCE },
            { "id": real::BOB, "name": "Twin", "avatar": "" },
            { "id": "1206166457415639099", "name": "Twin", "avatar": "" },
        ])))
        .answer("people.profile", |_| ok(json!({ "id": "1", "name": "x", "username": "x", "created_ms": 0, "friend_since_ms": BOB_SINCE })))
        .setting("chat", json!("rank"));
    for (key, value) in extra {
        builder = builder.setting(key, value.clone());
    }
    builder.start()
}

#[test]
fn a_friends_messages_get_their_badge_by_the_authors_id() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let mut fake = fake(&[]);
    let row = |fake: &mut Fake, n: &str, author: &str, name: &str, own: bool| {
        let mut request = real::decorate_request(&room, n, author, name, &[real::Part::Text("hi")]);
        request["own"] = json!(own);
        fake.decorate_request(request)
    };
    let d = row(&mut fake, real::MESSAGE, real::ALICE, "Alice", false);
    assert_eq!(d["author"][0]["text"], "👑 Royal", "the badge comes from the id the host sends: {d}");
    // A stranger gets nothing and costs no lookup.
    fake.clear();
    assert!(row(&mut fake, "1400000000000000002", real::CHANNEL, "Stranger", false).get("author").is_none());
    assert!(fake.called_with("people.profile").is_empty());
    // Two friends sharing a name are told apart by their ids: this one is looked up.
    row(&mut fake, "1400000000000000003", "1206166457415639099", "Twin", false);
    assert_eq!(fake.last("people.profile")["person"], "1206166457415639099");
    // Own messages never wear one.
    assert!(row(&mut fake, "1400000000000000004", real::ALICE, "Alice", true).get("author").is_none());
}

#[test]
fn the_chat_setting_switches_badge_style_and_off() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let mut fake = fake(&[("chat", json!("friend"))]);
    let mut row = |fake: &mut Fake| fake.decorate_request(real::decorate_request(&room, real::MESSAGE, real::ALICE, "Alice", &[real::Part::Text("hi")]));
    assert_eq!(row(&mut fake)["author"][0]["text"], "Friend");
    fake.change(json!({ "chat": "off" }));
    assert!(row(&mut fake).get("author").is_none());
    fake.change(json!({ "chat": "rank", "style": "name" }));
    assert_eq!(row(&mut fake)["author"][0]["text"], "Royal");
}

#[test]
fn members_and_profiles_use_bare_ids() {
    let mut fake = fake(&[("members", json!(true))]);
    let bare = fake.member(real::ALICE, "Alice", false, &[]);
    assert_eq!(bare["text"], "Royal", "{bare}");
    assert!(fake.member(real::CHANNEL, "Nobody", false, &[]).is_null());
    fake.profile_open(real::ALICE, Some(real::GUILD));
    let badge = fake.person_slot("profile.badges", real::ALICE).expect("Alice's badge").clone();
    assert!(badge.to_string().contains("royal.png"), "{badge}");
    // Ask for a friend with no date from the friends list: the profile call names them in a shape the host strips.
    fake.profile_open(real::BOB, Some(real::GUILD));
    let asked = fake.last("people.profile")["person"].as_str().unwrap().to_owned();
    assert!(asked == real::BOB || asked == format!("discord:{}", real::BOB), "{asked}");
    let text = words(&fake.slots["settings.page"]);
    assert!(!text.contains("discord:"), "{text}");
}
