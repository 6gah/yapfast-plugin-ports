//! Song Link in the helper: a song link is looked up once, the row is
//! decorated again, and a button opens the other service.
use ports_harness::{Fake, http_text, words};
use serde_json::json;

const LINK: &str = "https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC";

fn answer() -> String {
    json!({
        "entitiesByUniqueId": { "SPOTIFY_SONG::4u": { "title": "Song", "artistName": "Ada" } },
        "linksByPlatform": {
            "spotify": { "url": LINK, "nativeAppUriDesktop": "spotify:track:4u" },
            "tidal": { "url": "https://tidal.com/track/1", "nativeAppUriDesktop": "tidal://track/1" },
            "pandora": { "url": "https://pandora.com/x" }
        }
    })
    .to_string()
}

#[test]
fn a_link_is_looked_up_and_shown() {
    let mut fake = Fake::new("song-link").start();
    let body = format!("listen {LINK}");
    assert!(fake.decorate("discord:1:2", "d:1", "7", &body, false).as_object().is_none_or(|o| o.keys().all(|key| key == "body")));
    let asked = fake.waiting("http.fetch");
    assert_eq!(asked.len(), 1);
    assert!(asked[0]["url"].as_str().unwrap().starts_with("https://api.song.link/v1-alpha.1/links?url=https%3A%2F%2Fopen.spotify.com"));
    fake.decorate("discord:1:2", "d:2", "7", &body, false);
    assert_eq!(fake.waiting("http.fetch").len(), 1, "asked once");
    fake.finish("http.fetch", http_text(200, &answer()));
    assert!(!fake.called_with("ui.redecorate").is_empty());
    let card = fake.decorate("discord:1:2", "d:1", "7", &body, false);
    let shown = words(&card);
    assert!(shown.contains("Song") && shown.contains("Tidal") && shown.contains("Pandora"), "every service shows by default, as Equicord's: {shown}");
    fake.change(json!({ "show_pandora": false }));
    let shown = words(&fake.decorate("discord:1:2", "d:1", "7", &body, false));
    assert!(shown.contains("Tidal") && !shown.contains("Pandora"), "{shown}");
    fake.click("message", "go.tidal", "d:1");
    assert_eq!(fake.last("open.url"), json!({ "url": "https://tidal.com/track/1" }));
    // Spotify opens in its app by default (Equicord's native providers);
    // Tidal only with the switch for every service.
    fake.click("message", "go.spotify", "d:1");
    assert_eq!(fake.last("open.url"), json!({ "url": "spotify:track:4u" }));
    fake.change(json!({ "native_spotify": false }));
    fake.click("message", "go.spotify", "d:1");
    assert_eq!(fake.last("open.url"), json!({ "url": LINK }));
    fake.change(json!({ "native": true }));
    fake.click("message", "go.tidal", "d:1");
    assert_eq!(fake.last("open.url"), json!({ "url": "tidal://track/1" }));
    assert!(fake.storage["cache"].is_array());
    fake.keep_drawings("song-link");
    fake.assert_clean();
}

#[test]
fn the_page_has_equicords_sections() {
    let mut fake = Fake::new("song-link").start();
    fake.click("settings.page", "#opened", "");
    let page = fake.slots["settings.page"].to_string();
    for words in ["Lookup", "Services", "Desktop app", "show_boomplay", "native_apple_music", "settings_form"] {
        assert!(page.contains(words), "{words}: {page}");
    }
    fake.keep_drawings("song-link-page");
    fake.assert_clean();
}

#[test]
fn the_command_shows_a_dialog() {
    let mut fake = Fake::new("song-link").start();
    let said = fake.command("songlink", json!({ "url": "https://listen.tidal.com/track/1" }));
    assert!(said["notice"]["text"].as_str().unwrap().contains("take a moment"));
    fake.finish("http.fetch", http_text(200, &answer()));
    assert!(words(&fake.slots["dialog"]).contains("Spotify"));
    fake.assert_clean();
}

#[test]
fn a_lookup_that_finds_nothing_says_so() {
    let mut fake = Fake::new("song-link").start();
    fake.command("songlink", json!({ "url": "https://example.com/not-music" }));
    fake.finish("http.fetch", http_text(400, "{}"));
    assert!(fake.notices.iter().any(|n| n.to_string().contains("No alternative platforms")), "{:?}", fake.notices);
    fake.assert_clean();
}
