//! Blur NSFW, function test with real room ids: `rooms.get` says `nsfw`; lists
//! hold bare channel ids; the channel menu target is the room id
//! `discord:<guild>:<channel>`; a thread is its own channel id.
use ports_harness::real;
use ports_harness::{Fake, ok};
use serde_json::json;

fn start() -> Fake {
    Fake::new("blur-nsfw")
        .answer("rooms.get", |payload| {
            let room = payload["room"].as_str().unwrap_or_default();
            let mut view = real::room_view(room, "x");
            view["nsfw"] = json!(room.ends_with(real::THREAD));
            ok(view)
        })
        .answer("rooms.list", |_| ok(json!([])))
        .answer("servers.list", |_| ok(json!([])))
        .start()
}

fn blurred(fake: &mut Fake, room: &str, own: bool) -> bool {
    let out = fake.decorate(room, &real::message_id(real::MESSAGE), "Alice", "look", own);
    out["blur_media"] == json!(true)
}

#[test]
fn nsfw_rooms_dms_own_and_the_channel_menu_use_the_right_ids() {
    let mut fake = start();
    let chan = real::room(real::GUILD, real::CHANNEL);
    let nsfw = real::room(real::GUILD, real::THREAD);
    let dm = real::dm_room(real::DM_CHANNEL);
    assert!(!blurred(&mut fake, &chan, false));
    assert!(blurred(&mut fake, &nsfw, false), "an age-restricted room is covered");
    assert!(!blurred(&mut fake, &nsfw, true), "own pictures are left by default");
    fake.change(json!({ "own": true }));
    assert!(blurred(&mut fake, &nsfw, true));
    assert!(!blurred(&mut fake, &dm, false));
    fake.change(json!({ "dms": true }));
    assert!(blurred(&mut fake, &dm, false));
    // The menu on a channel: a room id in, the bare channel id in the setting.
    fake.menu("channel", &chan);
    assert!(!fake.toasts.is_empty());
    let stored = fake.called_with("settings.set").iter().rev().find(|call| call["key"] == "channels").map(|call| call["value"].as_str().unwrap_or_default().to_owned()).unwrap_or_default();
    assert_eq!(stored, real::CHANNEL, "bare channel id, not the room id: {stored}");
    assert!(blurred(&mut fake, &chan, false));
    // And again takes it off the list.
    fake.menu("channel", &chan);
    assert!(!blurred(&mut fake, &chan, false));
    // Ignored channels are compared by the bare channel id too.
    fake.change(json!({ "ignored": real::THREAD }));
    assert!(!blurred(&mut fake, &nsfw, false));
    fake.change(json!({ "ignored": "", "where": "all" }));
    assert!(blurred(&mut fake, &chan, false));
    fake.assert_clean();
}
