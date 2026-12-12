//! Wait For Slot in the real plugin helper: the queue, and the original's notification sound.
use std::{cell::Cell, rc::Rc};

use ports_harness::{Fake, base64, ok};
use serde_json::json;

const SOUND: &str = "https://raw.githubusercontent.com/Equicord/Equibored/main/sounds/waitForSlot/notification.mp3";
const ROOM: &str = "discord:1:5";

/// A voice channel with a limit of two, holding as many people as `people` says.
fn fake(people: &Rc<Cell<usize>>, notification_sound: bool) -> Fake {
    let people = people.clone();
    Fake::new("wait-for-slot")
        .setting("notification_sound", json!(notification_sound))
        .answer("rooms.get", move |_| {
            let voice: Vec<_> = (0..people.get()).map(|n| json!({ "id": n.to_string() })).collect();
            ok(json!({ "name": "Lounge", "voice": voice, "user_limit": 2 }))
        })
        .start()
}

fn download(fake: &mut Fake) {
    assert_eq!(fake.last("http.fetch")["url"], SOUND, "the original's NOTIFICATION_AUDIO_URL");
    let body = b"ID3 notification";
    fake.finish("http.fetch", ok(json!({ "status": 200, "headers": [], "url": SOUND, "bytes": body.len(), "body_base64": base64(body) })));
}

fn someone_leaves(fake: &mut Fake) {
    fake.event("voice_leave", Some(ROOM), None, false, json!({ "person": "9", "room": ROOM }));
}

#[test]
fn it_asks_for_its_sound_from_the_one_host_and_starts_clean() {
    let people = Rc::new(Cell::new(2));
    let mut fake = fake(&people, true);
    assert_eq!(fake.manifest["permissions"]["network"], json!(["raw.githubusercontent.com"]));
    download(&mut fake);
    fake.assert_clean();
}

#[test]
fn a_full_channel_stays_quiet_and_a_free_spot_plays_the_sound() {
    let people = Rc::new(Cell::new(2));
    let mut fake = fake(&people, true);
    download(&mut fake);
    fake.menu("vc-wait-for-slot", ROOM);
    someone_leaves(&mut fake);
    assert!(fake.called_with("audio.play").is_empty(), "somebody took the spot: still full");
    people.set(1);
    someone_leaves(&mut fake);
    assert_eq!(fake.last("audio.play"), json!({ "sound_base64": base64(b"ID3 notification") }));
    // The notice follows, as before.
    assert!(fake.slots["toast"].to_string().contains("A spot may have opened in Lounge"));
}

#[test]
fn the_setting_turns_the_sound_off_and_nothing_is_fetched() {
    let people = Rc::new(Cell::new(1));
    let mut fake = fake(&people, false);
    assert!(fake.called_with("http.fetch").is_empty(), "no sound wanted, none downloaded");
    fake.menu("vc-wait-for-slot", ROOM);
    fake.change(json!({ "queue_any": true }));
    fake.menu("vc-wait-for-slot", ROOM);
    someone_leaves(&mut fake);
    assert!(fake.called_with("audio.play").is_empty());
    assert!(fake.slots["toast"].to_string().contains("A spot may have opened"));
}
