//! Exit Sounds with the real `voice_state` payloads: `server` is the BARE guild (absent for a DM),
//! the room is `discord:<guild>:<channel>` / `discord:@me:<channel>`, and ending is `{room:null}`.
//! Rules are stored with the bare guild from `servers.list`, so they must compare equal.
use ports_harness::{Fake, ok, real};
use serde_json::{Value, json};

fn voice(room: &str, deafened: bool) -> Value {
    let guild = room.strip_prefix("discord:").and_then(|r| r.split_once(':')).map(|(g, _)| g).filter(|g| *g != "@me");
    let mut view = json!({ "room": room, "name": "Lounge", "phase": "connected", "muted": false, "deafened": deafened,
        "streaming": false, "video": false, "people": [{ "id": real::ME, "name": "me", "own": true, "muted": false, "deafened": false, "server_muted": false, "speaking": false, "streaming": false, "video": false }] });
    if let Some(guild) = guild {
        view["server"] = json!(guild);
    }
    view
}

fn ended() -> Value {
    json!({ "room": null, "people": [] })
}

fn leave(fake: &mut Fake, room: &str, deafened: bool) {
    fake.event("voice_state", Some(room), None, true, voice(room, deafened));
    fake.event("voice_state", None, None, true, ended());
}

/// A file of the person's own, switched on: what plays on this computer today.
fn with_sound(builder: ports_harness::Builder) -> Fake {
    builder
        .stored("files", json!([{ "id": 1, "name": "bye" }]))
        .stored("file.1", json!("UklGRg=="))
        .stored("pool", json!(["f:1"]))
        .start()
}

fn board(volume: u64) -> Value {
    json!({ "sound_base64": "UklGRg==", "volume": volume })
}

fn plays(fake: &Fake) -> usize {
    fake.called_with("audio.play").len()
}

#[test]
fn leaving_a_server_call_plays_and_a_server_rule_by_bare_guild_silences_it() {
    let mut fake = with_sound(Fake::new("exit-sounds")
        .stored("rules", json!([{ "place": real::GUILD, "name": "Cats", "server": true, "sound": "silent" }]))
        .answer("servers.list", |_| ok(json!([{ "id": real::GUILD, "name": "Cats", "muted": false, "muted_channels": [] }])))
        );
    leave(&mut fake, &real::room(real::GUILD, real::CHANNEL), false);
    assert_eq!(plays(&fake), 0, "the rule is stored with the bare guild and the payload's server is bare");
    leave(&mut fake, &real::room("1300000000000000099", real::CHANNEL), false);
    assert_eq!(fake.last("audio.play"), board(70));
}

#[test]
fn a_channel_rule_uses_the_room_id_and_picks_its_own_sound() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let mut fake = with_sound(Fake::new("exit-sounds").stored("rules", json!([{ "place": room, "name": "Lounge", "server": false, "sound": "f:1" }])));
    leave(&mut fake, &room, false);
    assert_eq!(fake.last("audio.play"), board(70));
}

#[test]
fn dm_calls_deafened_and_moves_follow_their_settings() {
    let dm = real::dm_room(real::DM_CHANNEL);
    let mut fake = with_sound(Fake::new("exit-sounds"));
    leave(&mut fake, &dm, false);
    assert_eq!(plays(&fake), 1, "a DM call (no server) plays by default");
    fake.change(json!({ "dm_calls": false }));
    leave(&mut fake, &dm, false);
    assert_eq!(plays(&fake), 1, "DM calls off");
    let room = real::room(real::GUILD, real::CHANNEL);
    leave(&mut fake, &room, true);
    assert_eq!(plays(&fake), 1, "deafened: silent by default");
    fake.change(json!({ "deafened": true }));
    leave(&mut fake, &room, true);
    assert_eq!(plays(&fake), 2);
    // Moving between channels: only when asked.
    let other = real::room(real::GUILD, real::THREAD);
    fake.event("voice_state", Some(&room), None, true, voice(&room, false));
    fake.event("voice_state", Some(&other), None, true, voice(&other, false));
    assert_eq!(plays(&fake), 2);
    fake.change(json!({ "move": true }));
    fake.event("voice_state", Some(&room), None, true, voice(&room, false));
    assert_eq!(plays(&fake), 3, "left `other` for `room`");
    // A mute toggle inside the same call is not leaving.
    fake.event("voice_state", Some(&room), None, true, voice(&room, false));
    assert_eq!(plays(&fake), 3);
    fake.assert_clean();
}

#[test]
fn volume_is_the_setting() {
    let mut fake = with_sound(Fake::new("exit-sounds").setting("volume", json!(25)));
    leave(&mut fake, &real::room(real::GUILD, real::CHANNEL), false);
    assert_eq!(fake.last("audio.play"), board(25));
}
