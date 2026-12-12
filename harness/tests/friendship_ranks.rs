//! Friendship Ranks in the helper: a friend's rank after their name, in the
//! member list and on their profile, from when the friendship began, asked
//! once per friend and kept.
use ports_harness::{Fake, ok, words};
use serde_json::json;

const ADA: &str = "175928847299117063";
const BOB: &str = "275928847299117063";
const EVE: &str = "375928847299117063";
/// The harness's clock is 2026-01-01; Ada has been a friend 12 days, Bob two
/// years and a day.
const ADA_SINCE: u64 = 1_766_188_800_000;
const BOB_SINCE: u64 = 1_704_067_200_000;

#[test]
fn friends_wear_their_rank() {
    let mut fake = Fake::new("friendship-ranks")
        .answer("people.friends", |_| ok(json!([{ "id": ADA, "name": "Ada", "avatar": "" }, { "id": BOB, "name": "Bob", "avatar": "", "since": BOB_SINCE }])))
        .answer("people.profile", |payload| {
            let since = if payload["person"] == ADA { ADA_SINCE } else { BOB_SINCE };
            ok(json!({ "id": "1", "name": "x", "username": "x", "created_ms": 0, "friend_since_ms": since }))
        })
        // The ranks in chat and the member list are this port's additions, off at first.
        .setting("chat", json!("rank"))
        .setting("members", json!(true))
        .start();
    let page = words(&fake.slots["settings.page"]);
    assert!(page.contains("🌱 Sprout") && page.contains("💞 Besties"), "{page}");
    assert!(fake.slots.get("profile.badges").is_none(), "nothing for everyone");
    assert_eq!(fake.called_with("people.friends").len(), 1);
    // The friends list dated Bob's friendship: no profile is read for him.
    assert_eq!(fake.storage["since"]["275928847299117063"], BOB_SINCE);

    // The first message asks when the friendship began; the answer redraws.
    assert!(fake.decorate("discord:1:2", "d:1", ADA, "hi", false).get("author").is_none());
    // The lookup leaves after the decoration's answer.
    fake.settle();
    assert_eq!(fake.last("people.profile")["person"], ADA);
    assert!(fake.called_with("ui.redecorate").len() >= 1);
    let ada = fake.decorate("discord:1:2", "d:1", ADA, "hi", false);
    assert_eq!(ada["author"][0]["text"], "🌱 Sprout", "{ada}");
    assert!(ada["author"][0]["tooltip"].as_str().unwrap().contains("friends for 12 days (since 20 Dec 2025)"), "{ada}");
    // Kept, so it's asked for once.
    assert_eq!(fake.storage["since"]["175928847299117063"], ADA_SINCE);
    fake.clear();
    fake.decorate("discord:1:2", "d:2", ADA, "again", false);
    assert_eq!(fake.called_with("people.profile").len(), 0, "kept, so asked for once");
    assert!(fake.called_with("app.now").is_empty(), "a decoration takes the clock as last read");

    // Someone who isn't a friend gets nothing, and isn't looked up.
    assert!(fake.decorate("discord:1:2", "d:3", EVE, "hey", false).get("author").is_none());
    assert!(fake.called_with("people.profile").is_empty());

    // The member list: Bob's date came with the friends list.
    let bob = fake.member(BOB, "Bob", false, &[]);
    assert_eq!(fake.called_with("people.profile").len(), 0, "Bob was never asked for");
    assert_eq!(bob["text"], "Royal", "the member list shows the name alone by default: {bob}");

    // A profile that opens gets its person's rank as a badge, the original's
    // picture, for them alone; a click opens the rank's dialog.
    fake.profile_open(BOB, Some("1"));
    let badge = fake.person_slot("profile.badges", BOB).expect("Bob's badge").clone();
    assert!(words(&badge).contains("Royal") && badge.to_string().contains("asset:assets/ranks/royal.png"), "{badge}");
    fake.click("profile.badges", "rank", BOB);
    let dialog = words(&fake.slots["dialog"]);
    assert!(dialog.contains("Royal") && dialog.contains("thick and thin"), "{dialog}");
    fake.profile_open(EVE, Some("1"));
    assert!(fake.person_slot("profile.badges", EVE).is_none(), "not a friend: nothing");
    assert!(fake.slots.get("profile.badges").is_none());
    fake.input(json!({ "kind": "widget", "slot": "settings.page", "id": "#opened", "value": "", "subject": "" }));
    let page = words(&fake.slots["settings.page"]);
    assert!(page.contains("2 friends, 2 of them with a date"), "{page}");
    fake.keep_drawings("friendship-ranks");

    // Ranks are the person's: renamed, and only the mark shown.
    fake.change(json!({ "style": "mark", "ranks": [{ "mark": "🐣", "name": "New", "days": 0, "description": "" }, { "mark": "🦉", "name": "Old", "days": 700, "description": "" }] }));
    assert_eq!(fake.decorate("discord:1:2", "d:1", BOB, "hi", false)["author"][0]["text"], "🦉");
    fake.change(json!({ "chat": "friend" }));
    assert_eq!(fake.decorate("discord:1:2", "d:1", ADA, "hi", false)["author"][0]["text"], "Friend");
    fake.menu("rank", BOB);
    assert!(words(&fake.slots["dialog"]).contains("Old"));
    fake.assert_clean();
}
