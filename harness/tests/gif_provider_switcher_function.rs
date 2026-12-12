//! GIF Provider Switcher, function pass: what is fetched and what a pick puts on the wire.
use ports_harness::{Fake, http_text, ok, real};
use serde_json::json;

const TENOR: &str = r#"{"results":[{"content_description":"a cat","itemurl":"https://tenor.com/view/cat-1","media_formats":{"tinygif":{"url":"https://media.tenor.com/c.gif"}}}]}"#;
const GIPHY: &str = r#"{"data":[{"title":"dog","url":"https://giphy.com/gifs/dog-2","images":{"fixed_height_small":{"url":"https://media2.giphy.com/d.gif"}}}]}"#;

#[test]
fn a_pick_in_a_real_room_sends_or_inserts_the_page_link_only() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let mut fake = Fake::new("gif-provider-switcher").setting("tenor_key", json!("K")).start();
    fake.event("room_selected", Some(&room), None, false, real::room_view(&room, "general"));
    fake.set_widget("picker.tab", "q", "a cat & dog", "");
    fake.click("picker.tab", "search", "");
    let url = fake.waiting("http.fetch")[0]["url"].as_str().unwrap().to_owned();
    assert!(url.contains("q=a%20cat%20%26%20dog") && url.contains("key=K") && url.contains("contentfilter=low"), "{url}");
    fake.finish("http.fetch", http_text(200, TENOR));
    // subject empty: the picker tab's room is the one last selected.
    fake.click("picker.tab", "g0", "");
    assert_eq!(fake.last("composer.insert"), json!({ "room": room, "text": "https://tenor.com/view/cat-1 " }));
    fake.change(json!({ "when_picked": "send" }));
    fake.click("picker.tab", "g0", "");
    assert_eq!(fake.last("messages.send"), json!({ "room": room, "body": "https://tenor.com/view/cat-1" }));
}

#[test]
fn giphy_and_the_rating_and_count_settings() {
    let mut fake = Fake::new("gif-provider-switcher")
        .setting("provider", json!("giphy"))
        .setting("giphy_key", json!("G k"))
        .setting("rating", json!("pg-13"))
        .setting("count", json!(7))
        .start();
    fake.set_widget("picker.tab", "q", "dog", "");
    fake.click("picker.tab", "search", "");
    let url = fake.waiting("http.fetch")[0]["url"].as_str().unwrap().to_owned();
    assert_eq!(url, "https://api.giphy.com/v1/gifs/search?api_key=G%20k&q=dog&limit=7&rating=pg-13");
    fake.finish("http.fetch", http_text(200, GIPHY));
    let dm = real::dm_room(real::DM_CHANNEL);
    fake.click("picker.tab", "g0", &dm);
    assert_eq!(fake.last("composer.insert"), json!({ "room": dm, "text": "https://giphy.com/gifs/dog-2 " }), "a subject room wins");
}

#[test]
fn started_after_the_room_was_opened() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let selected = room.clone();
    let mut fake = Fake::new("gif-provider-switcher")
        .setting("tenor_key", json!("K"))
        .answer("rooms.selected", move |_| ok(real::room_view(&selected, "general")))
        .start();
    fake.click("picker.tab", "search", "");
    fake.finish("http.fetch", http_text(200, TENOR));
    fake.click("picker.tab", "g0", "");
    assert_eq!(fake.last("composer.insert")["room"], json!(room));
}
