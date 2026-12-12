//! Open In App, function pass: the link hook offers the app URI for each service, and each
//! setting switches its service off.
use ports_harness::Fake;
use serde_json::{Value, json};

fn offer(fake: &mut Fake, url: &str) -> Value {
    fake.hook("link_open", json!({ "link": { "url": url } }))
}

#[test]
fn services_get_their_app_link() {
    let mut fake = Fake::new("open-in-app").start();
    for (url, label, uri) in [
        ("https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC?si=abc", "Open in Spotify", "spotify:track:4uLU6hMCjMI75M1A2tKUQC"),
        ("https://www.roblox.com/games/920587237/Adopt-Me", "Play in Roblox", "roblox://placeId=920587237"),
        ("https://t.me/durov", "Open in Telegram", "tg://resolve?domain=durov"),
    ] {
        let out = offer(&mut fake, url);
        assert_eq!(out["changed"]["link"]["offer"], json!({ "label": label, "uri": uri }), "{url}");
    }
    let out = offer(&mut fake, "https://example.com/track/1");
    assert_eq!(out, json!("unchanged"));
    fake.assert_clean();
}

#[test]
fn a_switched_off_service_offers_nothing() {
    let mut fake = Fake::new("open-in-app").setting("spotify", json!(false)).start();
    let out = offer(&mut fake, "https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC");
    assert_eq!(out, json!("unchanged"));
    let out = offer(&mut fake, "https://store.steampowered.com/app/620/");
    assert_eq!(out["changed"]["link"]["offer"]["uri"], "steam://openurl/https://store.steampowered.com/app/620/");
}
