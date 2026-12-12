//! Exit Sounds in the helper: leaving a call plays a sound here, the page's
//! switches pick which, and a server's or channel's rule changes it or keeps
//! it quiet.
use ports_harness::{Fake, ok, words};
use serde_json::{Value, json};

fn joined(room: &str, deafened: bool) -> Value {
    json!({ "room": room, "name": "Lounge", "server": "1", "phase": "connected", "muted": false,
            "deafened": deafened, "streaming": false, "video": false, "people": [] })
}

fn ended() -> Value {
    json!({ "room": null, "people": [] })
}

fn leaving_hook(room: &str) -> Value {
    json!({ "voice_leave": { "room": room } })
}

fn call_and_leave(fake: &mut Fake, room: &str, deafened: bool) {
    fake.event("voice_state", Some(room), None, true, joined(room, deafened));
    fake.event("voice_state", None, None, true, ended());
}

/// As the original's `disconnect()` patch: before the call closes
/// (`voice_pre_leave`) the sound named by its ID and server goes into the
/// call, and the call ending after doesn't send it again.
#[test]
fn leaving_sends_the_named_soundboard_sound_into_the_call_before_it_closes() {
    let mut fake = Fake::new("exit-sounds")
        .setting("sound_id", json!("555"))
        .setting("sound_guild", json!("1"))
        .answer("voice.state", |_| ok(json!(null)))
        .answer("servers.list", |_| ok(json!([{ "id": "1", "name": "Book Club", "muted": false, "muted_channels": [] }])))
        .start();
    assert!(fake.has("voice.soundboard"));
    fake.event("voice_state", Some("discord:1:9"), None, true, joined("discord:1:9", false));
    fake.hook("voice_pre_leave", leaving_hook("discord:1:9"));
    assert_eq!(fake.last("voice.soundboard_play"), json!({ "sound": "555", "server": "1" }));
    fake.event("voice_state", None, None, true, ended());
    assert_eq!(fake.called_with("voice.soundboard_play").len(), 1, "sent once, before the call closed");
    assert!(fake.called_with("audio.play").is_empty(), "nothing made up in its place");
    assert!(fake.toasts.is_empty(), "{:?}", fake.toasts);

    // A call that ends without a leave (moved out, disconnected) can't take it.
    call_and_leave(&mut fake, "discord:1:9", false);
    assert_eq!(fake.called_with("voice.soundboard_play").len(), 1);

    // Deafened: quiet, as the original returns while `isDeaf()`.
    fake.event("voice_state", Some("discord:1:9"), None, true, joined("discord:1:9", true));
    fake.hook("voice_pre_leave", leaving_hook("discord:1:9"));
    assert_eq!(fake.called_with("voice.soundboard_play").len(), 1);

    fake.click("settings.page", "#opened", "");
    let page = words(&fake.slots["settings.page"]);
    assert!(page.contains("everyone there hears it") && page.contains("Soundboard sound 555") && page.contains("Book Club"), "{page}");
    assert!(page.contains("Lounge · Book Club"), "the call you were in is offered: {page}");
    fake.keep_drawings("exit-sounds");

    fake.click("settings.page", "add.server", "");
    assert_eq!(fake.storage["rules"][0]["sound"], "silent");
    fake.event("voice_state", Some("discord:1:8"), None, true, joined("discord:1:8", false));
    fake.hook("voice_pre_leave", leaving_hook("discord:1:8"));
    assert_eq!(fake.called_with("voice.soundboard_play").len(), 1, "the server's rule is silence");
    fake.assert_clean();
}

/// Discord, or Yapfast for it, refusing the sound: the original's toast.
#[test]
fn a_refused_sound_says_what_the_original_says() {
    let mut fake = Fake::new("exit-sounds")
        .setting("sound_id", json!("555"))
        .answer("voice.state", |_| ok(json!(null)))
        .answer("voice.soundboard_play", |_| json!({ "error": { "message": "the soundboard doesn't offer sound 555 in this call" } }))
        .start();
    fake.event("voice_state", Some("discord:@me:9"), None, true, joined("discord:@me:9", false));
    fake.hook("voice_pre_leave", leaving_hook("discord:@me:9"));
    assert_eq!(fake.last("voice.soundboard_play"), json!({ "sound": "555" }), "no server: one of Discord's own");
    assert_eq!(fake.toasts, vec!["Oops! Something went wrong.".to_owned()]);
}

/// Preview, as the original's button: the sound's file from Discord's CDN,
/// played here at 50.
#[test]
fn preview_plays_the_sounds_file_from_discords_cdn() {
    let mut fake = Fake::new("exit-sounds").setting("sound_id", json!("555")).answer("voice.state", |_| ok(json!(null))).start();
    fake.click("settings.page", "play.s_board", "");
    let asked = fake.finish(
        "http.fetch",
        ok(json!({ "status": 200, "url": "https://cdn.discordapp.com/soundboard-sounds/555", "bytes": 4, "body_base64": "UklGRg==" })),
    );
    assert_eq!(asked["url"], "https://cdn.discordapp.com/soundboard-sounds/555");
    fake.settle();
    assert_eq!(fake.last("audio.play"), json!({ "sound_base64": "UklGRg==", "volume": 50 }));
    assert!(fake.called_with("voice.soundboard_play").is_empty(), "a preview stays here");
}

#[test]
fn nothing_is_asked_for_until_a_sound_id_is_set() {
    let mut fake = Fake::new("exit-sounds").answer("voice.state", |_| ok(json!(null))).start();
    fake.event("voice_state", Some("discord:1:9"), None, true, joined("discord:1:9", false));
    fake.hook("voice_pre_leave", leaving_hook("discord:1:9"));
    fake.event("voice_state", None, None, true, ended());
    assert!(fake.toasts.is_empty() && fake.called_with("audio.play").is_empty() && fake.called_with("voice.soundboard_play").is_empty(), "as the original, which does nothing without a sound");
}

/// A file is asked for, checked, read in with `http.read` (which needs no
/// capability: the body `files.open` kept is the plugin's own), kept and
/// played; one too long is refused and let go.
#[test]
fn a_file_is_asked_for_checked_read_and_played() {
    let mut fake = Fake::new("exit-sounds")
        .answer("voice.state", |_| ok(json!(null)))
        .answer("files.open", |_| ok(json!({ "opened": true, "body": 7, "name": "long.ogg", "bytes": 900000, "type": "audio/ogg" })))
        .start();
    fake.click("settings.page", "import", "");
    let asked = fake.last("files.open");
    assert_eq!(asked["extensions"], json!(["wav", "ogg", "mp3"]));
    assert!(fake.toasts.last().unwrap().contains("up to 744 KB"), "{:?}", fake.toasts);
    assert_eq!(fake.last("http.release"), json!({ "body": 7 }), "the copy is let go");
    assert!(fake.called_with("http.read").is_empty());

    let mut fake = Fake::new("exit-sounds")
        .answer("voice.state", |_| ok(json!(null)))
        .answer("files.open", |_| ok(json!({ "opened": true, "body": 8, "name": "bye.wav", "bytes": 4, "type": "audio/wav" })))
        .answer("http.read", |_| ok(json!({ "data_base64": "UklGRg==", "offset": 0, "bytes": 4, "eof": true })))
        .start();
    fake.click("settings.page", "import", "");
    assert_eq!(fake.last("http.read")["body"], 8);
    assert_eq!(fake.last("http.release"), json!({ "body": 8 }));
    assert_eq!(fake.storage["file.1"], "UklGRg==");
    assert_eq!(fake.storage["pool"], json!(["s:board", "f:1"]));
    assert!(fake.toasts.last().unwrap().contains("Added bye"), "{:?}", fake.toasts);
    fake.click("settings.page", "play.f_1", "");
    assert_eq!(fake.last("audio.play"), json!({ "sound_base64": "UklGRg==", "volume": 70 }));
    fake.assert_clean();
}

/// Yapfast lets an idle plugin go; the call ending starts it again, after
/// the call is gone, and the call it kept says there was one to leave: a
/// file of the person's still plays, the soundboard sound can't go.
#[test]
fn a_plugin_started_again_by_the_leave_still_plays() {
    let mut fake = Fake::new("exit-sounds")
        .answer("voice.state", |_| ok(json!(null)))
        .stored("call", json!({ "room": "discord:1:9", "name": "Lounge", "server": "1", "deafened": false }))
        .stored("files", json!([{ "id": 1, "name": "bye" }]))
        .stored("file.1", json!("UklGRg=="))
        .stored("pool", json!(["f:1"]))
        .setting("sound_id", json!("555"))
        .start();
    fake.event("voice_state", None, None, true, ended());
    assert_eq!(fake.last("audio.play"), json!({ "sound_base64": "UklGRg==", "volume": 70 }));
    assert!(fake.called_with("voice.soundboard_play").is_empty());
    assert!(!fake.storage.contains_key("call"), "forgotten once left");
    fake.event("voice_state", Some("discord:1:9"), None, true, joined("discord:1:9", false));
    assert_eq!(fake.storage["call"]["room"], "discord:1:9");
    fake.assert_clean();
}
