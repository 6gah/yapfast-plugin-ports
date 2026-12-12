//! Open In App in the helper: a store link is offered to its app, and a
//! service turned off isn't.
use ports_harness::Fake;
use serde_json::json;

fn link(fake: &mut Fake, url: &str) -> serde_json::Value {
    fake.hook("link_open", json!({ "link": { "url": url } }))
}

#[test]
fn links_are_offered_to_their_apps() {
    let mut fake = Fake::new("open-in-app").setting("steam", json!(false)).start();
    let spotify = link(&mut fake, "https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC");
    assert_eq!(spotify["changed"]["link"]["offer"], json!({ "label": "Open in Spotify", "uri": "spotify:track:4uLU6hMCjMI75M1A2tKUQC" }));
    let roblox = link(&mut fake, "https://www.roblox.com/games/920587237/Adopt-Me");
    assert_eq!(roblox["changed"]["link"]["offer"]["uri"], "roblox://placeId=920587237");
    assert_eq!(link(&mut fake, "https://store.steampowered.com/app/620/"), json!("unchanged"));
    assert_eq!(link(&mut fake, "https://example.com/"), json!("unchanged"));
    // Equicord's two.
    let vrcx = link(&mut fake, "https://vrchat.com/home/user/usr_1");
    assert_eq!(vrcx["changed"]["link"]["offer"], json!({ "label": "Open in VRCX", "uri": "vrcx://user/usr_1" }));
    let telegram = link(&mut fake, "https://t.me/durov");
    assert_eq!(telegram["changed"]["link"]["offer"]["uri"], "tg://resolve?domain=durov");
    // The page: the switches in three groups.
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("\"Music\"") && page.contains("\"Other apps\"") && page.contains("telegram"), "{page}");
    fake.keep_drawings("open-in-app");
    fake.assert_clean();
}
