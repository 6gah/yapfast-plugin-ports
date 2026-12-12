//! Better Activities, function test with real shapes: `people.members` rows
//! carry BARE ids and the activity line the host builds (a custom status wins
//! over a game); member decorate requests and the user menu carry bare ids;
//! the ignore list must match whichever shape it was stored in.
use ports_harness::real;
use ports_harness::{Fake, ok};
use serde_json::json;

fn start() -> Fake {
    Fake::new("better-activities")
        .answer("people.members", |_| {
            ok(json!([
                { "id": real::ALICE, "name": "alice", "display_name": "Alice", "roles": [], "activity": "Playing Factorio" },
                { "id": real::BOB, "name": "bob", "display_name": "Bob", "roles": [], "activity": "<:pog:1500000000000000001> Playing hard to get" },
                { "id": real::ME, "name": "me", "roles": [], "activity": "Listening to Spotify" },
            ]))
        })
        .answer("people.friends", |_| ok(json!([{ "id": real::BOB, "name": "Bob", "avatar": "" }])))
        .start()
}

#[test]
fn marks_follow_the_bare_member_ids_and_a_status_with_an_emoji_is_no_game() {
    let mut fake = start();
    assert_eq!(fake.member(real::ALICE, "Alice", false, &[])["icon"], "gamepad");
    assert!(fake.member(real::BOB, "Bob", false, &[]).is_null(), "a custom status that starts with an emoji is not a game");
    assert_eq!(fake.member(real::ME, "Me", false, &[])["icon"], "music");
    // The prefixed form (a timeline id) of the same person finds the same row.
    assert_eq!(fake.member(&real::person_id(real::ALICE), "Alice", false, &[])["icon"], "gamepad");
    fake.assert_clean();
}

#[test]
fn hiding_someone_works_from_either_id_shape_and_toggles() {
    for target in [real::ALICE.to_owned(), real::person_id(real::ALICE)] {
        let mut fake = start();
        assert_eq!(fake.member(real::ALICE, "Alice", false, &[])["icon"], "gamepad");
        fake.menu("hide", &target);
        assert!(fake.member(real::ALICE, "Alice", false, &[]).is_null(), "hidden from {target}");
        assert!(fake.toasts.iter().any(|toast| toast.contains("Alice")), "{:?}", fake.toasts);
        assert!(!fake.toasts.iter().any(|toast| toast.contains("discord:") || toast.contains(real::ALICE)), "{:?}", fake.toasts);
        fake.menu("hide", real::ALICE);
        assert_eq!(fake.member(real::ALICE, "Alice", false, &[])["icon"], "gamepad", "the same menu again shows them once more");
        fake.assert_clean();
    }
}

#[test]
fn the_kind_switches_and_bots_apply() {
    let mut fake = start();
    fake.change(json!({ "playing": false }));
    assert!(fake.member(real::ALICE, "Alice", false, &[]).is_null());
    fake.change(json!({ "member_list": false, "playing": true }));
    assert!(fake.member(real::ALICE, "Alice", false, &[]).is_null());
    fake.change(json!({ "member_list": true, "names": true }));
    assert_eq!(fake.member(real::ALICE, "Alice", false, &[])["text"], "Factorio");
    fake.assert_clean();
}
