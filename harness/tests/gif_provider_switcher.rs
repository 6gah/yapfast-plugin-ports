//! GIF Provider Switcher in the helper: the tab searches the chosen provider
//! with the original's keys and a pick is sent, or goes into the composer.
use ports_harness::{Fake, http_text, words};
use serde_json::json;

#[test]
fn a_search_shows_gifs_and_a_pick_is_sent_as_the_original_does() {
    let mut fake = Fake::new("gif-provider-switcher").answer("app.locale", |_| ports_harness::ok(json!({ "locale": "en-US", "utc_offset_minutes": 0 }))).start();
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({}));
    fake.set_widget("picker.tab", "q", "cats", "discord:1:2");
    fake.click("picker.tab", "search", "discord:1:2");
    let asked = fake.waiting("http.fetch");
    assert!(asked[0]["url"].as_str().unwrap().starts_with("https://api.tenor.com/v1/search?key=3Z0688EVWYKH&locale=en_us") && asked[0]["url"].as_str().unwrap().contains("q=cats"));
    let body = json!({ "results": [{ "id": "77", "title": "a cat", "itemurl": "https://tenor.com/view/cat", "media": [{ "tinygif": { "url": "https://media.tenor.com/c.gif" } }] }] }).to_string();
    fake.finish("http.fetch", http_text(200, &body));
    assert!(fake.slots["picker.tab"].to_string().contains("https://media.tenor.com/c.gif"));
    fake.click("picker.tab", "g0", "discord:1:2");
    assert_eq!(fake.last("messages.send"), json!({ "room": "discord:1:2", "body": "https://tenor.com/view/cat" }));
    let share = fake.waiting("http.fetch");
    assert_eq!(share[0]["url"], "https://api.tenor.com/v1/registershare?key=3Z0688EVWYKH&locale=en_us&id=77&q=cats");
    fake.finish("http.fetch", http_text(200, "{}"));
    fake.change(json!({ "when_picked": "insert" }));
    fake.click("picker.tab", "g0", "discord:1:2");
    assert_eq!(fake.last("composer.insert"), json!({ "room": "discord:1:2", "text": "https://tenor.com/view/cat " }));
    fake.finish("http.fetch", http_text(200, "{}"));
    fake.keep_drawings("gif-provider-switcher");
    fake.assert_clean();
}

#[test]
fn giphy_can_be_chosen_and_trending_needs_no_search_words() {
    let mut fake = Fake::new("gif-provider-switcher").start();
    fake.set_widget("picker.tab", "provider", "giphy", "");
    let url = fake.waiting("http.fetch")[0]["url"].as_str().unwrap().to_owned();
    assert!(url.starts_with("https://api.giphy.com/v1/gifs/trending?api_key=Gc7131jiJuvI7IdN0HZ1D7nh0ow5BU6g&lang=en"), "{url}");
    assert!(!url.contains("rating="), "the original asks for no rating: {url}");
    fake.assert_clean();
}

#[test]
fn several_providers_and_klipy() {
    let mut fake = Fake::new("gif-provider-switcher").setting("both", json!(true)).start();
    fake.set_widget("picker.tab", "q", "cats", "");
    fake.click("picker.tab", "search", "");
    let asked = fake.waiting("http.fetch");
    assert_eq!(asked.len(), 2, "Tenor and Giphy together: {asked:?}");
    let tenor = json!({ "results": [{ "id": "1", "title": "t", "itemurl": "https://tenor.com/view/t", "media": [{ "tinygif": { "url": "https://media.tenor.com/t.gif" } }] }] }).to_string();
    let giphy = json!({ "data": [{ "title": "g", "url": "https://giphy.com/gifs/g", "images": { "fixed_height_small": { "url": "https://media2.giphy.com/g.gif" } } }] }).to_string();
    for request in asked {
        let url = request["url"].as_str().unwrap().to_owned();
        let body = if url.contains("tenor") { &tenor } else { &giphy };
        fake.finish("http.fetch", http_text(200, body));
    }
    let tab = fake.slots["picker.tab"].to_string();
    assert!(tab.contains("media.tenor.com/t.gif") && tab.contains("media2.giphy.com/g.gif") && tab.contains("Search Tenor and Giphy"), "{tab}");
    fake.set_widget("picker.tab", "provider", "Klipy", "");
    assert!(words(&fake.slots["picker.tab"]).contains("Klipy is Discord's own GIF search"));
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("\"both\""), "{page}");
    fake.keep_drawings("gif-provider-switcher-page");
    fake.assert_clean();
}

/// The tab draws a picture's first frame and a picture may be 752 KiB: it asks for the still each
/// provider sends (the original's `preview`), never the animated rendition that can be over the cap.
#[test]
fn the_tab_draws_the_stills_not_the_animated_renditions() {
    let mut fake = Fake::new("gif-provider-switcher").setting("both", json!(true)).start();
    fake.set_widget("picker.tab", "q", "cats", "");
    fake.click("picker.tab", "search", "");
    let asked = fake.waiting("http.fetch");
    let tenor = json!({ "results": [{ "id": "1", "title": "t", "itemurl": "https://tenor.com/view/t", "media": [{ "tinygif": { "url": "https://media.tenor.com/t/M.gif", "preview": "https://media.tenor.com/t/N.png" } }] }] }).to_string();
    let giphy = json!({ "data": [{ "title": "g", "url": "https://giphy.com/gifs/g", "images": { "fixed_height_small": { "url": "https://media1.giphy.com/g/100.gif" }, "fixed_height_small_still": { "url": "https://media1.giphy.com/g/100_s.gif" } } }] }).to_string();
    for request in asked {
        let body = if request["url"].as_str().unwrap().contains("tenor") { &tenor } else { &giphy };
        fake.finish("http.fetch", http_text(200, body));
    }
    let tab = fake.slots["picker.tab"].to_string();
    assert!(tab.contains("t/N.png") && tab.contains("g/100_s.gif"), "{tab}");
    assert!(!tab.contains("M.gif") && !tab.contains("g/100.gif"), "{tab}");
}
