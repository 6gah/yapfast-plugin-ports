//! Music Rich Presence in the helper: the song comes from the service, the
//! activity follows the settings, Spotify and games hide it.
use ports_harness::{Fake, http_text, ok};
use serde_json::{Value, json};

const NOW: u64 = 1_767_225_600_000;

fn lastfm(name: &str, playing: bool) -> String {
    let attr = if playing { r#","@attr":{"nowplaying":"true"}"# } else { "" };
    format!(
        r##"{{"recenttracks":{{"track":[{{"name":"{name}","url":"https://www.last.fm/music/B/_/{name}","artist":{{"#text":"The Beatles"}},"album":{{"#text":"1"}},"image":[{{"size":"large","#text":"https://lastfm.freetls.fastly.net/i/u/174s/abc.png"}}]{attr}}}]}}}}"##
    )
}

fn base() -> ports_harness::Builder {
    Fake::new("music-rich-presence").setting("username", json!("me"))
}

fn url_of(call: &Value) -> String {
    call["url"].as_str().unwrap().to_owned()
}

#[test]
fn last_fm_song_becomes_the_activity() {
    let mut fake = base().start();
    // Start-up asks once; no scrobbler key of its own means Vencord's shared key.
    let asked = url_of(&fake.waiting("http.fetch")[0]);
    assert!(asked.starts_with("https://ws.audioscrobbler.com/2.0/?method=user.getrecenttracks"), "{asked}");
    assert!(asked.contains("user=me") && asked.contains("limit=1") && asked.contains("api_key=790c37d90400163a5a5fe00d6ca32ef0"), "{asked}");
    fake.finish("http.fetch", http_text(200, &lastfm("Hey Jude", true)));
    let set = fake.last("activity.set");
    assert_eq!(set["name"], "some music");
    assert_eq!(set["kind"], "playing");
    assert_eq!((set["details"].as_str(), set["state"].as_str()), (Some("Hey Jude"), Some("The Beatles")));
    assert_eq!(set["large_image"], "https://lastfm.freetls.fastly.net/i/u/174s/abc.png");
    assert_eq!(set["large_text"], "1");
    assert_eq!((set["small_image"].as_str(), set["small_text"].as_str()), (Some("lastfm-small"), Some("lastfm")));
    assert_eq!(set["application_id"], "1108588077900898414");
    assert!(set.get("buttons").is_none() && set.get("start_ms").is_none());
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("Hey Jude") && page.contains("The Beatles - 1"), "{page}");
    // The same song again costs the one request and no new activity.
    fake.tick("poll");
    assert_eq!(fake.waiting("http.fetch").len(), 1);
    let before = fake.called_with("activity.set").len();
    fake.finish("http.fetch", http_text(200, &lastfm("Hey Jude", true)));
    assert_eq!(fake.called_with("activity.set").len(), before);
    // Nothing playing clears it.
    fake.tick("poll");
    fake.finish("http.fetch", http_text(200, &lastfm("Hey Jude", false)));
    assert_eq!(fake.called_with("activity.clear").len(), 1);
    fake.keep_drawings("music-rich-presence");
    fake.assert_clean();
}

#[test]
fn every_setting_changes_the_activity() {
    let mut fake = base().setting("name_format", json!("artist_first")).setting("use_listening", json!(true)).setting("state_format", json!("artist_album")).start();
    fake.finish("http.fetch", http_text(200, &lastfm("Hey Jude", true)));
    let set = fake.last("activity.set");
    assert_eq!((set["name"].as_str(), set["kind"].as_str(), set["state"].as_str()), (Some("The Beatles - Hey Jude"), Some("listening"), Some("The Beatles - 1")));
    fake.change(json!({ "name_format": "status_name", "status_name": "{title} by {artist}", "show_elapsed": true, "share_username": true, "track_button": true }));
    let set = fake.last("activity.set");
    assert_eq!(set["name"], "Hey Jude by The Beatles");
    assert!(set["start_ms"].as_u64().is_some());
    assert_eq!(set["buttons"], json!([{ "label": "Last.FM Profile", "url": "https://www.last.fm/user/me" }, { "label": "Open on Last.FM", "url": "https://www.last.fm/music/B/_/Hey Jude" }]));
    fake.change(json!({ "show_album_cover": false, "missing_art": "placeholder" }));
    assert_eq!(fake.last("activity.set")["large_image"], "placeholder");
    fake.change(json!({ "missing_art": "logo" }));
    let set = fake.last("activity.set");
    assert_eq!(set["large_image"], "lastfm-large");
    assert!(set.get("small_image").is_none());
    fake.change(json!({ "show_album_cover": true, "show_logo": false }));
    let set = fake.last("activity.set");
    assert!(set.get("small_image").is_none() && set["large_image"].as_str().unwrap().starts_with("https://"));
    // Another username asks again at once.
    fake.change(json!({ "username": "you", "api_key": "mine" }));
    let asked = url_of(&fake.waiting("http.fetch")[0]);
    assert!(asked.contains("user=you") && asked.contains("api_key=mine"), "{asked}");
    fake.assert_clean();
}

#[test]
fn spotify_and_games_hide_it() {
    let mut fake = base().start();
    fake.finish("http.fetch", http_text(200, &lastfm("Hey Jude", true)));
    let sets = fake.called_with("activity.set").len();
    fake.event("spotify_state", None, None, true, json!({ "playing": true }));
    assert_eq!(fake.called_with("activity.clear").len(), 1);
    // Hidden, it asks nothing.
    fake.tick("poll");
    assert!(fake.waiting("http.fetch").is_empty());
    assert!(fake.slots["settings.page"].to_string().contains("Hidden while Spotify is playing"));
    fake.event("spotify_state", None, None, true, json!({ "playing": false }));
    assert_eq!(fake.waiting("http.fetch").len(), 1, "it asks again when it can show");
    fake.finish("http.fetch", http_text(200, &lastfm("Hey Jude", true)));
    assert_eq!(fake.called_with("activity.set").len(), sets + 1);
    // Games hide it only when asked to.
    fake.event("game_start", None, None, true, json!({ "name": "Factorio", "started_ms": NOW }));
    assert_eq!(fake.called_with("activity.clear").len(), 1);
    fake.change(json!({ "hide_with_activity": true }));
    assert_eq!(fake.called_with("activity.clear").len(), 2);
    fake.event("game_stop", None, None, true, json!({ "name": "Factorio" }));
    fake.change(json!({ "hide_with_spotify": false }));
    fake.event("spotify_state", None, None, true, json!({ "playing": true }));
    assert_eq!(fake.called_with("activity.clear").len(), 2, "Hide With Spotify off keeps it shown");
    fake.assert_clean();
}

#[test]
fn the_start_with_no_settings_and_failures_are_quiet() {
    let mut fake = Fake::new("music-rich-presence").start();
    assert!(fake.waiting("http.fetch").is_empty(), "no username, no request");
    assert!(fake.slots["settings.page"].to_string().contains("Enter your username"));
    fake.change(json!({ "username": "me" }));
    fake.finish("http.fetch", http_text(500, "oops"));
    assert!(fake.called_with("activity.set").is_empty());
    assert!(fake.slots["settings.page"].to_string().contains("error 500"));
    // As the originals: every check asks again, no backing off.
    fake.tick("poll");
    assert_eq!(fake.waiting("http.fetch").len(), 1);
    fake.finish("http.fetch", http_text(403, r#"{"error":6,"message":"User not found"}"#));
    assert!(fake.slots["settings.page"].to_string().contains("User not found"));
    assert!(fake.called_with("ui.toast").is_empty() && fake.called_with("messages.send").is_empty());
    fake.assert_clean();
}

#[test]
fn deezers_unmarked_scrobble_counts_for_a_while() {
    let body = lastfm("Song", false).replace(r#""image""#, r#""date":{"uts":"1767225400"},"image""#);
    let mut fake = base().setting("recent_minutes", json!(7)).start();
    fake.finish("http.fetch", http_text(200, &body));
    assert_eq!(fake.last("activity.set")["details"], "Song");
    // Off (the default), the same unmarked scrobble is nothing playing.
    let mut off = base().start();
    off.finish("http.fetch", http_text(200, &body));
    assert!(off.called_with("activity.set").is_empty());
}

#[test]
fn listenbrainz_with_ids_asks_for_a_cover() {
    let now = r#"{"payload":{"listens":[{"playing_now":true,"track_metadata":{"track_name":"Song","artist_name":"Band","release_name":"LP","additional_info":{"recording_mbid":"rec1","release_mbid":"rel1","release_group_mbid":"grp1","artist_mbids":["art1"],"music_service_name":"tidal.com"}}}]}}"#;
    let mut fake = base().setting("backend", json!("listenbrainz")).setting("name_format", json!("service_name")).start();
    assert_eq!(url_of(&fake.waiting("http.fetch")[0]), "https://api.listenbrainz.org/1/user/me/playing-now");
    fake.finish("http.fetch", http_text(200, now));
    assert_eq!(url_of(&fake.waiting("http.fetch")[0]), "https://coverartarchive.org/release/rel1");
    // The release has no art: the release group is tried.
    fake.finish("http.fetch", http_text(404, "{}"));
    assert_eq!(url_of(&fake.waiting("http.fetch")[0]), "https://coverartarchive.org/release-group/grp1");
    fake.finish("http.fetch", http_text(200, r#"{"images":[{"thumbnails":{"large":"http://coverartarchive.org/release/rel1/1-500.jpg"}}]}"#));
    let set = fake.last("activity.set");
    assert_eq!(set["name"], "tidal.com");
    assert_eq!(set["large_image"], "https://coverartarchive.org/release/rel1/1-500.jpg");
    assert_eq!((set["small_image"].as_str(), set["small_text"].as_str()), (Some("listenbrainz-small"), Some("listenbrainz")));
    // Its links are ListenBrainz's.
    fake.change(json!({ "track_button": true, "share_username": true }));
    assert_eq!(fake.last("activity.set")["buttons"], json!([{ "label": "ListenBrainz Profile", "url": "https://listenbrainz.org/user/me" }, { "label": "Open on ListenBrainz", "url": "https://listenbrainz.org/track/rec1" }]));
    // The song is known for 15 minutes: the next check is the one request.
    fake.tick("poll");
    fake.finish("http.fetch", http_text(200, now));
    assert!(fake.waiting("http.fetch").is_empty());
    fake.assert_clean();
}

#[test]
fn listenbrainz_without_ids_searches_musicbrainz() {
    let now = r#"{"payload":{"listens":[{"playing_now":true,"track_metadata":{"track_name":"Song","artist_name":"Band","release_name":"LP","additional_info":{"isrc":"US123"}}}]}}"#;
    let mut fake = base().setting("backend", json!("listenbrainz")).start();
    fake.finish("http.fetch", http_text(200, now));
    let first = url_of(&fake.waiting("http.fetch")[0]);
    assert!(first.starts_with("https://musicbrainz.org/ws/2/recording/?fmt=json&limit=1&query=isrc%3AUS123"), "{first}");
    // Nothing by ISRC: by name.
    fake.finish("http.fetch", http_text(200, r#"{"recordings":[]}"#));
    let second = url_of(&fake.waiting("http.fetch")[0]);
    assert!(second.contains("artist%3A%22Band%22%20AND%20recording%3A%22Song%22%20AND%20release%3A%22LP%22"), "{second}");
    fake.finish("http.fetch", http_text(200, r#"{"recordings":[{"id":"rec9","releases":[{"id":"relA","title":"Other","release-group":{"id":"grpA"}},{"id":"relB","title":"LP","release-group":{"id":"grpB"}}]}]}"#));
    assert_eq!(url_of(&fake.waiting("http.fetch")[0]), "https://coverartarchive.org/release/relB", "the release named as the scrobble's is picked");
    fake.finish("http.fetch", http_text(200, r#"{"images":[{"thumbnails":{"large":"https://x/a.jpg"}}]}"#));
    assert_eq!(fake.last("activity.set")["large_image"], "https://x/a.jpg");
    fake.assert_clean();
}

#[test]
fn a_self_hosted_server_and_its_missing_addresses() {
    let mut fake = base().setting("backend", json!("listenbrainz_compatible")).start();
    assert!(fake.waiting("http.fetch").is_empty());
    assert!(fake.slots["settings.page"].to_string().contains("Provide both the API Base URL"));
    fake.change(json!({ "instance_url": "https://lb.example.org/", "instance_api_url": "https://api.lb.example.org" }));
    assert_eq!(url_of(&fake.waiting("http.fetch")[0]), "https://api.lb.example.org/1/user/me/playing-now");
    fake.finish("http.fetch", http_text(200, r#"{"payload":{"listens":[{"playing_now":true,"track_metadata":{"track_name":"S","artist_name":"B","additional_info":{"recording_mbid":"r"}}}]}}"#));
    // No release ids and no video: no cover to look for.
    assert!(fake.waiting("http.fetch").is_empty());
    fake.change(json!({ "track_button": true }));
    assert_eq!(fake.last("activity.set")["buttons"][0]["url"], "https://lb.example.org/track/r");
}

#[test]
fn the_youtube_and_soundcloud_buttons_look_the_song_up_once() {
    let mut fake = base().setting("youtube_button", json!(true)).setting("soundcloud_key", json!("secret")).start();
    fake.finish("http.fetch", http_text(200, &lastfm("Hey Jude", true)));
    assert_eq!(url_of(&fake.waiting("http.fetch")[0]), "https://www.last.fm/music/B/_/Hey Jude");
    fake.finish("http.fetch", http_text(200, r#"<a data-youtube-url="https://www.youtube.com/watch?v=abc">"#));
    let sc = fake.waiting("http.fetch")[0].clone();
    assert!(url_of(&sc).starts_with("https://api-v2.soundcloud.com/search?q=The%20Beatles%20-%201%20-%20Hey%20Jude"), "{sc}");
    assert!(sc["headers"].to_string().contains("OAuth secret"), "{sc}");
    fake.finish("http.fetch", http_text(200, r#"{"collection":[{"kind":"track","title":"Hey Jude","permalink_url":"https://soundcloud.com/b/hj"}]}"#));
    assert_eq!(fake.last("activity.set")["buttons"], json!([{ "label": "Listen on YouTube", "url": "https://www.youtube.com/watch?v=abc" }, { "label": "Listen on Soundcloud", "url": "https://soundcloud.com/b/hj" }]));
    // Asked again, the same song is not looked up again.
    fake.tick("poll");
    fake.finish("http.fetch", http_text(200, &lastfm("Hey Jude", true)));
    assert!(fake.waiting("http.fetch").is_empty());
    fake.assert_clean();
    let _ = ok(json!(true));
}

#[test]
fn the_page_draws_every_setting_once() {
    let fake = base().start();
    let manifest: Value = serde_json::from_str(&std::fs::read_to_string(ports_harness::folder("music-rich-presence").join("yapfast-plugin.json")).unwrap()).unwrap();
    let page = fake.slots["settings.page"].to_string();
    for setting in manifest["settings"].as_array().unwrap() {
        let key = setting["key"].as_str().unwrap();
        assert_eq!(page.matches(&format!("\"{key}\"")).count(), 1, "{key}");
    }
}

#[test]
fn the_first_failure_clears_the_presence_unless_asked_to_wait_and_backing_off_is_a_setting() {
    let mut fake = base().start();
    fake.finish("http.fetch", http_text(200, &lastfm("Hey Jude", true)));
    assert_eq!(fake.called_with("activity.set").len(), 1);
    fake.tick("poll");
    fake.finish("http.fetch", http_text(500, "oops"));
    assert_eq!(fake.called_with("activity.clear").len(), 1, "cleared on the first failure, as Vencord's");
    let mut slow = base().setting("clear_after", json!(3)).setting("back_off", json!(true)).start();
    slow.finish("http.fetch", http_text(200, &lastfm("Hey Jude", true)));
    slow.tick("poll");
    slow.finish("http.fetch", http_text(500, "oops"));
    assert!(slow.called_with("activity.clear").is_empty(), "waits for three");
    slow.tick("poll");
    assert!(slow.waiting("http.fetch").is_empty(), "backs off after a failure");
}

#[test]
fn a_listenbrainz_scrobble_with_no_album_says_unknown_as_the_original() {
    let now = r#"{"payload":{"listens":[{"playing_now":true,"track_metadata":{"track_name":"Song","artist_name":"Band","additional_info":{"recording_mbid":"rec1"}}}]}}"#;
    let mut fake = base().setting("backend", json!("listenbrainz")).start();
    fake.finish("http.fetch", http_text(200, now));
    let set = fake.last("activity.set");
    assert!(set.to_string().contains("Unknown"), "{set}");
}
