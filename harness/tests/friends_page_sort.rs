//! Friends Page Sort in the helper: the order, hidden rows, badges and
//! tooltips each friend's row is marked with, the menu rows, the mutual
//! servers lookup and the settings page.
use ports_harness::{Fake, ok, words};
use serde_json::{Value, json};

const ADA: &str = "175928847299117063";
const BOB: &str = "275928847299117063";
const CY: &str = "375928847299117063";
const EVE: &str = "475928847299117063";
/// The harness's clock is 2026-01-01.
const ADA_SINCE: u64 = 1_704_067_200_000; // 1 Jan 2024
const BOB_SINCE: u64 = 1_766_188_800_000; // 20 Dec 2025

fn start(settings: &[(&str, Value)], stored: &[(&str, Value)]) -> Fake {
    start_with(settings, stored, json!([]))
}

fn start_with(settings: &[(&str, Value)], stored: &[(&str, Value)], members: Value) -> Fake {
    let mut builder = Fake::new("friends-page-sort")
        .answer("people.friends", |_| ok(json!([
            { "id": BOB, "name": "bob", "avatar": "", "since": BOB_SINCE },
            { "id": ADA, "name": "Ada", "avatar": "", "since": ADA_SINCE },
            { "id": CY, "name": "cy", "avatar": "" },
        ])))
        .answer("people.members", move |_| ok(members.clone()))
        .answer("servers.list", |_| ok(json!([{ "id": "11", "name": "the hangout" }, { "id": "12", "name": "raid night" }])))
        .answer("people.profile", |payload| {
            let servers = if payload["person"] == ADA { json!([{ "id": "11" }, { "id": "12" }]) } else { json!([{ "id": "12" }]) };
            ok(json!({ "id": "1", "name": "x", "username": "x", "created_ms": 0, "mutual_servers": servers, "mutual_friends": 3 }))
        });
    // The manifest's default is Yapfast's own order; most tests want a sort.
    if !settings.iter().any(|(key, _)| *key == "sort_by") {
        builder = builder.setting("sort_by", json!("name"));
    }
    for (key, value) in settings {
        builder = builder.setting(key, value.clone());
    }
    for (key, value) in stored {
        builder = builder.stored(key, value.clone());
    }
    let mut fake = builder.start();
    fake.settle();
    fake
}

fn order(fake: &Fake, person: &str) -> Option<i64> {
    fake.place("friend", person).and_then(|mark| mark["order"].as_i64())
}

fn badges(fake: &Fake, person: &str) -> Vec<String> {
    fake.place("friend", person)
        .map(|mark| mark["badges"].as_array().into_iter().flatten().map(|badge| badge["text"].as_str().unwrap_or_default().to_owned()).collect())
        .unwrap_or_default()
}

#[test]
fn friends_are_ordered_by_name_and_dated_at_start() {
    let fake = start(&[], &[]);
    assert_eq!((order(&fake, ADA), order(&fake, BOB), order(&fake, CY)), (Some(0), Some(1), Some(2)));
    assert_eq!(badges(&fake, ADA), ["1 Jan 2024"]);
    assert_eq!(badges(&fake, BOB), ["20 Dec 2025"]);
    assert!(badges(&fake, CY).is_empty(), "no date, no badge");
    let tip = fake.place("friend", ADA).unwrap()["tooltip"].as_str().unwrap();
    assert!(tip.contains("Friends since 1 Jan 2024 (2 years)"), "{tip}");
    assert!(fake.called_with("people.profile").is_empty(), "mutual servers are off");
    assert!(words(&fake.slots["settings.page"]).contains("3 friends") || words(&fake.slots["settings.page"]).contains("around now"));
    fake.assert_clean();
}

#[test]
fn every_sort_orders_the_rows() {
    let mut fake = start(&[], &[]);
    fake.change(json!({ "sort_reverse": true }));
    assert_eq!((order(&fake, CY), order(&fake, BOB), order(&fake, ADA)), (Some(0), Some(1), Some(2)));
    fake.change(json!({ "sort_reverse": false, "sort_by": "since" }));
    assert_eq!((order(&fake, ADA), order(&fake, BOB), order(&fake, CY)), (Some(0), Some(1), Some(2)), "oldest first, no date last");
    fake.change(json!({ "sort_reverse": true }));
    assert_eq!((order(&fake, BOB), order(&fake, ADA), order(&fake, CY)), (Some(0), Some(1), Some(2)), "newest first, no date still last");
    fake.change(json!({ "sort_by": "yapfast", "sort_reverse": false }));
    assert_eq!(order(&fake, ADA), None, "Yapfast's order: nothing ordered");
    fake.assert_clean();
}

#[test]
fn status_sort_follows_presence_after_a_pause() {
    let mut fake = start(&[("sort_by", json!("status"))], &[]);
    fake.event("presence", None, None, false, json!({ "person": CY, "name": "cy", "presence": "online", "friend": true }));
    fake.event("presence", None, None, false, json!({ "person": BOB, "name": "bob", "presence": "idle", "friend": true }));
    // Not at once: one reorder for the burst.
    assert_eq!(order(&fake, ADA), Some(0));
    fake.tick("settle");
    assert_eq!((order(&fake, CY), order(&fake, BOB), order(&fake, ADA)), (Some(0), Some(1), Some(2)));
    fake.assert_clean();
}

#[test]
fn favorite_and_hide_from_the_menu_and_back_from_the_page() {
    let mut fake = start(&[], &[]);
    fake.menu("favorite", CY);
    assert_eq!(order(&fake, CY), Some(0), "favorites first");
    assert_eq!(badges(&fake, CY), [""], "a star");
    assert_eq!(fake.place("friend", CY).unwrap()["badges"][0]["icon"], "star");
    assert!(fake.toasts.last().unwrap().contains("cy is a favorite now"), "{:?}", fake.toasts);
    assert_eq!(fake.storage["favorites"], json!([CY]));
    fake.menu("hide", BOB);
    assert_eq!(fake.place("friend", BOB).unwrap()["hidden"], true);
    fake.settle();
    let page = words(&fake.slots["settings.page"]);
    assert!(page.contains("1 hidden"), "{page}");
    fake.keep_drawings("friends-page-sort");
    fake.click("settings.page", &format!("show:{BOB}"), "");
    assert!(fake.place("friend", BOB).is_none_or(|mark| mark["hidden"] != true));
    assert_eq!(fake.storage["hidden"], json!([]));
    // Hiding a favorite makes them no favorite.
    fake.menu("hide", CY);
    assert_eq!(fake.storage["favorites"], json!([]));
    assert_eq!(fake.place("friend", CY).unwrap()["hidden"], true);
    // Not a friend: only a word.
    fake.menu("favorite", EVE);
    assert!(fake.toasts.last().unwrap().contains("aren't on your friends list"));
    // The switches turn the features off.
    fake.change(json!({ "add_hidden_category": false, "add_favorized_category": false }));
    assert!(fake.place("friend", CY).is_none_or(|mark| mark["hidden"] != true));
    assert!(badges(&fake, CY).is_empty());
    assert!(fake.place("friend", ADA).is_none_or(|mark| mark["hidden"] != true));
    fake.assert_clean();
}

#[test]
fn date_badge_style_and_switch() {
    let mut fake = start(&[], &[]);
    fake.change(json!({ "date_style": "length" }));
    assert_eq!(badges(&fake, ADA), ["2 years"]);
    assert_eq!(badges(&fake, BOB), ["12 days"]);
    fake.change(json!({ "add_relationship_date": false }));
    assert!(badges(&fake, ADA).is_empty());
    assert!(fake.place("friend", ADA).unwrap()["tooltip"].is_null());
    fake.assert_clean();
}

#[test]
fn mutual_servers_are_asked_one_at_a_time_and_kept() {
    let mut fake = start(&[("sort_by", json!("mutual_servers"))], &[]);
    fake.change(json!({ "add_mutual_guild": true }));
    fake.settle();
    assert_eq!(fake.called_with("people.profile").len(), 1, "one at a time");
    fake.tick("next");
    fake.tick("next");
    assert_eq!(fake.called_with("people.profile").len(), 3);
    assert_eq!(badges(&fake, ADA), ["1 Jan 2024", "2 servers"]);
    assert_eq!(badges(&fake, BOB), ["20 Dec 2025", "1 server"]);
    let tip = fake.place("friend", ADA).unwrap()["tooltip"].as_str().unwrap();
    assert!(tip.contains("Mutual servers: the hangout, raid night") && tip.contains("3 mutual friends"), "{tip}");
    // Fewest first: Bob and Cy (one each, by name), then Ada.
    assert_eq!((order(&fake, BOB), order(&fake, CY), order(&fake, ADA)), (Some(0), Some(1), Some(2)));
    assert!(fake.storage["mutual"][ADA]["servers"].as_array().unwrap().len() == 2);
    fake.clear();
    fake.click("settings.page", "relookup", "");
    fake.settle();
    assert_eq!(fake.called_with("people.profile").len(), 1, "asked anew after Look up again");
    fake.assert_clean();
}

#[test]
fn a_failed_lookup_is_quiet_and_a_new_friend_is_marked() {
    let mut fake = Fake::new("friends-page-sort")
        .setting("sort_by", json!("name"))
        .setting("add_mutual_guild", json!(true))
        .answer("people.friends", |_| ok(json!([{ "id": ADA, "name": "Ada", "avatar": "" }])))
        .answer("people.profile", |_| json!({ "error": { "message": "no" } }))
        .start();
    fake.settle();
    assert_eq!(order(&fake, ADA), Some(0));
    assert!(fake.toasts.is_empty());
    fake.event("relationship_add", None, None, false, json!({ "person": BOB, "name": "bob" }));
    fake.settle();
    assert!(fake.called_with("people.friends").len() >= 2);
}

#[test]
fn the_menu_rows_hide_themselves_when_their_switch_is_off() {
    let manifest: Value = serde_json::from_str(include_str!("../../plugins/friends-page-sort/yapfast-plugin.json")).unwrap();
    let menus = manifest["menus"].as_array().unwrap();
    for (menu, setting) in menus.iter().zip(["add_favorized_category", "add_hidden_category"]) {
        assert_eq!(menu["when"]["own"], false);
        assert_eq!(menu["when"]["is_bot"], false);
        assert_eq!(menu["when"]["setting"]["setting"], setting);
    }
    assert_eq!(manifest["settings"].as_array().unwrap().iter().find(|s| s["key"] == "sort_by").unwrap()["default"], "yapfast");
}

#[test]
fn the_open_conversations_members_seed_the_status_sort() {
    let fake = start_with(&[("sort_by", json!("status"))], &[], json!([{ "person": CY, "roles": [], "presence": "online" }]));
    // Cy is online in the open room: first, without any presence event.
    assert_eq!((order(&fake, CY), order(&fake, ADA), order(&fake, BOB)), (Some(0), Some(1), Some(2)), "{:?}", fake.called_with("people.members"));
    fake.assert_clean();
}
