//! ReviewDB in the helper: a profile's User Reviews card and the menu's View
//! Reviews fetch a person's reviews and show them, with paging.
use ports_harness::{Fake, http_text, words};
use serde_json::json;

#[test]
fn reviews_are_fetched_and_shown() {
    let mut fake = Fake::new("review-db")
        .answer("people.get", |_| ports_harness::ok(json!({ "id": "343383572805058560", "name": "Marcus", "username": "marcus" })))
        .start();
    assert!(fake.slots.get("profile.section").is_none(), "nothing for everyone");
    let body = json!({ "success": true, "hasNextPage": true, "reviewCount": 141, "reviews": [
        { "id": 0, "type": 3, "sender": { "discordID": "1", "username": "Warning", "badges": [] }, "comment": "Be nice", "timestamp": 1795016792 },
        { "id": 9, "type": 0, "sender": { "discordID": "2", "username": "ada", "badges": [{ "name": "Donor" }],
            "profilePhoto": "https://cdn.discordapp.com/avatars/2/abc.png?size=128" }, "comment": "great person", "timestamp": 1795016792 },
        { "id": 10, "type": 0, "sender": { "discordID": "3", "username": "bo", "profilePhoto": "https://elsewhere.test/a.png" }, "comment": "kind", "timestamp": 1795016792 }
    ] }).to_string();
    // A profile that opens asks ReviewDB and gets its User Reviews card, for it alone.
    fake.profile_open("343383572805058560", Some("1"));
    let asked = fake.finish("http.fetch", http_text(200, &body));
    assert_eq!(asked["url"], "https://manti.vendicated.dev/api/reviewdb/users/343383572805058560/reviews?limit=4");
    let tree = fake.person_slot("profile.section", "343383572805058560").expect("a section").clone();
    let section = words(&tree);
    assert!(section.contains("User Reviews") && section.contains("ada") && section.contains("bo") && !section.contains("Warning"), "{section}");
    assert!(tree.to_string().contains("https://cdn.discordapp.com/avatars/2/abc.png?size=32") && !tree.to_string().contains("elsewhere.test"), "{tree}");
    // Opened again soon after: kept, not asked again.
    fake.profile_open("343383572805058560", Some("1"));
    assert_eq!(fake.called_with("http.fetch").len(), 1);
    fake.click("profile.section", "open", "343383572805058560");
    let asked = fake.finish("http.fetch", http_text(200, &body));
    assert_eq!(asked["url"], "https://manti.vendicated.dev/api/reviewdb/users/343383572805058560/reviews?limit=50");
    let shown = words(&fake.slots["dialog"]);
    assert!(shown.contains("great person") && shown.contains("marcus's Reviews (141 Reviews)") && shown.contains("Be nice"), "{shown}");
    assert!(shown.find("Be nice").unwrap() < shown.find("great person").unwrap(), "the warning first");
    fake.keep_drawings("review-db");
    fake.click("dialog", "older", "discord:1:2");
    assert!(fake.waiting("http.fetch")[0]["url"].as_str().unwrap().ends_with("offset=50&limit=50"));
    fake.finish("http.fetch", http_text(200, &body));
    // A profile with no reviews says so.
    fake.profile_open("999999999999999999", None);
    fake.finish("http.fetch", http_text(200, r#"{"success":true,"hasNextPage":false,"reviewCount":0,"reviews":[]}"#));
    assert!(fake.person_slot("profile.section", "999999999999999999").unwrap().to_string().contains("No reviews yet"));
    fake.menu("reviews", "123456789012345678");
    assert_eq!(fake.waiting("http.fetch").len(), 1);
    fake.assert_clean();
}

#[test]
fn reviewers_to_hide_are_picked_by_name_and_old_ids_move_over() {
    let mut fake = Fake::new("review-db").setting("blocked", json!("2, 77")).start();
    assert_eq!(fake.storage["hidden"]["people"][0]["id"], "2", "{:?}", fake.storage);
    assert_eq!(fake.storage["hidden"]["people"][1]["id"], "77");
    let body = json!({ "success": true, "hasNextPage": false, "reviewCount": 2, "reviews": [
        { "id": 9, "type": 0, "sender": { "discordID": "2", "username": "ada", "badges": [] }, "comment": "great person", "timestamp": 1795016792 },
        { "id": 10, "type": 0, "sender": { "discordID": "3", "username": "bo", "badges": [] }, "comment": "kind", "timestamp": 1795016792 }
    ] }).to_string();
    fake.menu("reviews", "343383572805058560");
    fake.finish("http.fetch", http_text(200, &body));
    let shown = words(&fake.slots["dialog"]);
    assert!(!shown.contains("great person") && shown.contains("kind"), "{shown}");

    // The page: the original's settings and buttons, then the list; bo, a
    // reviewer just seen, is offered by name.
    fake.input(json!({ "kind": "widget", "slot": "settings.page", "id": "#opened", "value": "", "subject": "" }));
    let page = fake.slots["settings.page"].to_string();
    let text = words(&fake.slots["settings.page"]);
    assert!(text.contains("Reviewers to hide \u{b7} 2") && text.contains("Support ReviewDB development") && text.contains("Hide a reviewer"), "{text}");
    assert!(page.contains(r#""options":["notices","hide_timestamps","hide_blocked","section"]"#) && !page.contains(r#""blocked""#), "{page}");
    fake.set_widget("settings.page", "hidden.pick", "bo", "");
    fake.click("settings.page", "hidden.add", "");
    assert_eq!(fake.storage["hidden"]["people"][2]["name"], "bo");
    assert!(!words(&fake.slots["dialog"]).contains("kind"), "the open dialog leaves bo out at once");
    fake.click("settings.page", "website", "");
    assert_eq!(fake.last("open.url"), json!({ "url": "https://reviewdb.mantikafasi.dev" }));
    fake.keep_drawings("review-db-page");
    fake.assert_clean();
}
