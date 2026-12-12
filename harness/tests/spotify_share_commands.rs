//! Spotify Share Commands in the helper: each command reads what plays and
//! sends a link, with the message in front; nothing playing says so.
use ports_harness::{Fake, ok};
use serde_json::json;

#[test]
fn the_commands_share_what_plays() {
    let mut fake = Fake::new("spotify-share-commands")
        .answer("spotify.now", |_| ok(json!({ "playing": true, "track": "Song", "artists": ["Ada"], "album": "Alb", "uri": "spotify:track:xyz" })))
        .start();
    fake.command_in("track", json!({ "message": "listen" }), "discord:1:2");
    assert_eq!(fake.last("messages.send"), json!({ "room": "discord:1:2", "body": "listen https://open.spotify.com/track/xyz" }));
    fake.command_in("artist", json!({}), "discord:1:2");
    assert_eq!(fake.last("messages.send")["body"], "https://open.spotify.com/search/Ada/artists");
    fake.command_in("album", json!({}), "discord:1:2");
    assert!(fake.last("messages.send")["body"].as_str().unwrap().ends_with("/albums"));
    fake.assert_clean();
}

#[test]
fn a_late_answer_still_sends_and_silence_is_said() {
    let mut fake = Fake::new("spotify-share-commands").answer("spotify.now", |_| ports_harness::pending("1")).start();
    fake.command_in("track", json!({}), "discord:1:2");
    assert!(fake.called_with("messages.send").is_empty());
    fake.finish("spotify.now", ok(json!({ "playing": false })));
    assert!(fake.called_with("messages.send").is_empty());
    assert!(fake.toasts.last().unwrap().contains("not listening") && fake.notices.is_empty(), "a corner card, no strip over the chat");
    fake.keep_drawings("spotify-share-commands");
    fake.assert_clean();
}
