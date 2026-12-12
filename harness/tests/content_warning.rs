//! Content Warning in the helper: trigger words are covered with spoiler
//! marks, the page picks where it works, and the tester shows what is covered.
use ports_harness::{Fake, ok, pending, words};
use serde_json::json;

fn quiet(answer: &serde_json::Value) -> bool {
    answer.is_null() || answer.as_object().is_some_and(|o| o.keys().all(|key| key == "body"))
}

fn rooms() -> serde_json::Value {
    json!([
        { "id": "discord:10:11", "name": "general", "network": "discord", "server": "10" },
        { "id": "discord:20:21", "name": "memes", "network": "discord", "server": "20" },
        { "id": "discord:@me:30", "name": "Ada", "network": "discord", "dm": true }
    ])
}

#[test]
fn trigger_words_are_covered_until_clicked() {
    let mut fake = Fake::new("content-warning")
        .setting("words", json!([{ "word": "spider" }, { "word": "gore" }]))
        .answer("rooms.list", |_| ok(rooms()))
        .answer("servers.list", |_| pending("later"))
        .start();
    let covered = fake.decorate("discord:10:11", "d:1", "7", "a big Spider and some gore", false);
    assert_eq!(covered["marks"], json!([{ "text": "Spider", "style": "spoiler" }, { "text": "gore", "style": "spoiler" }]));
    assert_eq!(covered["annotation"]["tone"], "warning");
    assert_eq!(covered["blur_media"], true);
    assert!(quiet(&fake.decorate("discord:10:11", "d:2", "7", "nothing to see", false)));

    fake.change(json!({ "notice": "words", "blur_media": false }));
    let named = fake.decorate("discord:10:11", "d:3", "7", "gore", false);
    assert_eq!(named["annotation"]["text"], "Covered: gore");
    assert!(named.get("blur_media").is_none_or(|blur| blur == false));
    // Back to the default (pictures covered too), so the kept rows show it.
    fake.change(json!({ "blur_media": true }));
    assert!(!fake.called_with("ui.redecorate").is_empty(), "a changed setting asks again");

    fake.change(json!({ "own": false }));
    assert!(quiet(&fake.decorate("discord:10:11", "d:4", "me", "gore", true)), "your own are left alone");

    // The pickers offer the sidebar's channels and servers, a server named
    // by one of its channels until servers.list answers, which redraws the
    // page and doesn't ask again.
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("\"#general\"") && page.contains("Server with #general") && page.contains("#memes") && page.contains("Ada"), "{page}");
    fake.finish("servers.list", ok(json!([{ "id": "10", "name": "Fox Den", "muted": false }])));
    assert_eq!(fake.called_with("servers.list").len(), 1, "a late answer doesn't ask again");
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("#general · Fox Den") && page.contains("\"Fox Den\"") && page.contains("Server with #memes"), "{page}");
    assert!(page.contains("Matching") && page.contains("What is covered") && page.contains("[\"regex\",\"whole_word\",\"case\"]"), "sections: {page}");

    // Only a listed channel now.
    fake.set_widget("settings.page", "scope.mode", "Only in these", "");
    assert!(quiet(&fake.decorate("discord:10:11", "d:5", "7", "gore", false)), "nothing is listed");
    fake.set_widget("settings.page", "scope.pick.channels", "#general · Fox Den", "");
    fake.click("settings.page", "scope.add.channels", "");
    assert_eq!(fake.storage["scope"]["channels"][0]["id"], "discord:10:11");
    assert!(!quiet(&fake.decorate("discord:10:11", "d:6", "7", "gore", false)));
    assert!(quiet(&fake.decorate("discord:20:21", "d:7", "7", "gore", false)), "another channel");

    fake.change(json!({ "cover": "message" }));
    let whole = fake.decorate("discord:10:11", "d:8", "7", "the **gore** was bad", false);
    let marks: Vec<&str> = whole["marks"].as_array().unwrap().iter().map(|m| m["text"].as_str().unwrap()).collect();
    assert_eq!(marks, vec!["was bad", "gore", "the"]);

    fake.set_widget("settings.page", "probe", "no spiders here", "");
    let page = words(&fake.slots["settings.page"]);
    assert!(page.contains("Would be covered") && page.contains("spider"), "{page}");
    fake.keep_drawings("content-warning");
    fake.assert_clean();
}

#[test]
fn a_bad_pattern_says_why_and_the_rest_still_work() {
    let mut fake = Fake::new("content-warning")
        .setting("regex", json!(true))
        .setting("words", json!([{ "word": "(" }, { "word": "blood(y)?" }]))
        .answer("rooms.list", |_| ok(rooms()))
        .start();
    let covered = fake.decorate("discord:10:11", "d:1", "7", "bloody", false);
    assert_eq!(covered["marks"][0]["text"], "bloody");
    let page = words(&fake.slots["settings.page"]);
    assert!(page.contains("Works") && page.contains("blood(y)?"), "{page}");
    fake.assert_clean();
}
