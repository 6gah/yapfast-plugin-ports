//! DeArrow in the helper: a YouTube link is asked about once, then a card.
use ports_harness::{Fake, http_text, words};

const BRANDING: &str = r#"{"titles":[{"title":">Honest title","votes":2,"original":false}],"thumbnails":[{"timestamp":12.5,"original":false,"votes":1}]}"#;

#[test]
fn a_link_is_asked_about_once_and_then_drawn() {
    let mut fake = Fake::new("dearrow").start();
    let first = fake.decorate("discord:1:2", "d:1", "9", "watch https://youtu.be/dQw4w9WgXcQ", false);
    assert!(first.get("tree").is_none());
    assert_eq!(fake.last("http.fetch")["url"], "https://sponsor.ajay.app/api/branding?videoID=dQw4w9WgXcQ");
    fake.finish("http.fetch", http_text(200, BRANDING));
    assert!(fake.methods().contains(&"ui.redecorate".to_owned()));
    let card = fake.decorate("discord:1:2", "d:1", "9", "watch https://youtu.be/dQw4w9WgXcQ", false);
    assert!(words(&card["tree"]).contains("Honest title"), "{card}");
    // The embed's look: the YouTube line with Vencord's logo button, the title, the thumbnail.
    let logo = &card["tree"]["rows"][0]["cells"][1];
    assert_eq!((logo["src"].as_str(), logo["id"].as_str()), (Some("asset:assets/logo.png"), Some("dearrow.dQw4w9WgXcQ")));
    let image = &card["tree"]["rows"][2]["cells"][0];
    assert_eq!(image["src"], "https://dearrow-thumb.ajay.app/api/v1/getThumbnail?videoID=dQw4w9WgXcQ&time=12.5");
    assert_eq!(fake.called_with("http.fetch").len(), 1);
    // Vencord's Dearrow button restores the video, and dearrows it again.
    fake.click("message", "dearrow.dQw4w9WgXcQ", "d:1");
    let restored = fake.decorate("discord:1:2", "d:1", "9", "watch https://youtu.be/dQw4w9WgXcQ", false);
    assert!(!words(&restored["tree"]).contains("Honest title") && restored.to_string().contains("Click to dearrow"), "{restored}");
    fake.click("message", "dearrow.dQw4w9WgXcQ", "d:1");
    let again = fake.decorate("discord:1:2", "d:1", "9", "watch https://youtu.be/dQw4w9WgXcQ", false);
    assert!(words(&again["tree"]).contains("Honest title"));
    fake.assert_clean();
}

#[test]
fn text_without_youtube_and_unvoted_videos_draw_nothing() {
    let mut fake = Fake::new("dearrow").start();
    assert!(fake.decorate("discord:1:2", "d:1", "9", "no links, only yo", false).get("tree").is_none());
    assert!(fake.called_with("http.fetch").is_empty());
    fake.decorate("discord:1:2", "d:2", "9", "https://youtu.be/aaaaaaaaaaa", false);
    fake.finish("http.fetch", http_text(404, "{}"));
    assert!(fake.decorate("discord:1:2", "d:2", "9", "https://youtu.be/aaaaaaaaaaa", false).get("tree").is_none());
}

#[test]
fn drawn_for_the_screenshots() {
    let mut fake = Fake::new("dearrow").start();
    let body = "this one https://youtu.be/dQw4w9WgXcQ and https://www.youtube.com/watch?v=aaaaaaaaaaa";
    fake.decorate("discord:1:2", "d:1", "9", body, false);
    let long = r#"{"titles":[{"title":"A careful, two hour look at how the new rail line was planned, argued over and finally built, with every vote","votes":3,"original":false}],"thumbnails":[{"timestamp":61.0,"original":false,"votes":2}]}"#;
    let calls = fake.waiting("http.fetch");
    assert_eq!(calls.len(), 2, "{calls:?}");
    fake.finish("http.fetch", http_text(200, BRANDING));
    fake.finish("http.fetch", http_text(200, long));
    let card = fake.decorate("discord:1:2", "d:1", "9", body, false);
    assert!(words(&card["tree"]).contains("rail line"), "{card}");
    fake.assert_clean();
    fake.keep_drawings("dearrow");
}
