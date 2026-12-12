//! DeArrow with the real decorate request: the body is the TIMELINE body (mentions as `@Name`,
//! links as typed), the message is `d:<snowflake>`, the click comes back from the row.
use ports_harness::{Fake, http_text, real::{self, Part::*}, words};
use serde_json::json;

const BRANDING: &str = r#"{"titles":[{"title":">Honest title","votes":2,"original":false}],"thumbnails":[{"timestamp":12.5,"original":false,"votes":1}]}"#;

fn room() -> String {
    real::room(real::GUILD, real::CHANNEL)
}

fn body(link: &str) -> String {
    real::shown_text(&[Text("hey "), User { id: real::BOB, name: "Bob" }, Text(&format!(" watch {link} ")), Emoji { name: "wave", id: real::EMOJI, animated: false }])
}

#[test]
fn a_video_in_a_rendered_body_is_asked_for_and_drawn_with_the_right_urls() {
    let mut fake = Fake::new("dearrow").start();
    let id = real::message_id(real::MESSAGE);
    let text = body("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=30s");
    fake.decorate(&room(), &id, "Alice", &text, false);
    assert_eq!(fake.last("http.fetch")["url"], "https://sponsor.ajay.app/api/branding?videoID=dQw4w9WgXcQ");
    fake.finish("http.fetch", http_text(200, BRANDING));
    let card = fake.decorate(&room(), &id, "Alice", &text, false);
    assert!(words(&card["tree"]).contains("Honest title"), "{card}");
    let tree = card["tree"].to_string();
    assert!(tree.contains("getThumbnail?videoID=dQw4w9WgXcQ&time=12.5"), "{tree}");
    assert!(!tree.contains("discord:") && !tree.contains("d:1400"), "no Yapfast id in what is drawn: {tree}");
    // The click's widget id carries the VIDEO id, whatever message it is on.
    fake.click("message", "dearrow.dQw4w9WgXcQ", &id);
    let flipped = fake.decorate(&room(), &id, "Alice", &text, false);
    assert!(!words(&flipped["tree"]).contains("Honest title"), "{flipped}");
}

#[test]
fn settings_choose_titles_thumbnails_and_the_button() {
    let mut fake = Fake::new("dearrow").start();
    let text = body("https://youtu.be/aaaaaaaaaaa");
    fake.decorate(&room(), "d:1", "Alice", &text, false);
    fake.finish("http.fetch", http_text(200, BRANDING));
    fake.change(json!({ "replace_elements": "titles" }));
    let titles = fake.decorate(&room(), "d:1", "Alice", &text, false);
    assert!(words(&titles["tree"]).contains("Honest title") && !titles.to_string().contains("getThumbnail"), "{titles}");
    fake.change(json!({ "replace_elements": "thumbnails" }));
    let thumbs = fake.decorate(&room(), "d:1", "Alice", &text, false);
    assert!(!words(&thumbs["tree"]).contains("Honest title") && thumbs.to_string().contains("getThumbnail"), "{thumbs}");
    fake.change(json!({ "replace_elements": "all", "hide_button": true }));
    assert!(!fake.decorate(&room(), "d:1", "Alice", &text, false).to_string().contains("dearrow.aaaaaaaaaaa"));
    // Your own links: only when asked.
    fake.change(json!({ "mine": false, "hide_button": false }));
    assert!(fake.decorate(&room(), "d:2", "Me", &text, true).get("tree").is_none());
}
