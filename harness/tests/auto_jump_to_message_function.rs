//! Auto Jump To Message, function test with the real live message shape: what
//! the toast SAYS must be readable (no `<@id>`/`<:e:id>`/`<t:..>`), the jump goes
//! to the `d:` message, mutes are compared as bare ids.
use ports_harness::real::{self, Part::*};
use ports_harness::{Fake, ok};
use serde_json::json;

fn start() -> Fake {
    Fake::new("auto-jump-to-message")
        .answer("rooms.get", |payload| ok(real::room_view(payload["room"].as_str().unwrap(), "general")))
        .answer("people.get", |payload| match payload["person"].as_str() {
            Some(id) if id == real::ME => ok(json!({ "id": id, "name": "me", "display_name": "Mia" })),
            _ => ports_harness::denied("no such person"),
        })
        .answer("servers.list", |_| {
            ok(json!([
                { "id": real::GUILD, "name": "Fox", "muted": false, "muted_channels": [real::THREAD] },
                { "id": "1300000000000000099", "name": "Muted", "muted": true, "muted_channels": [] }
            ]))
        })
        .start()
}

fn say(fake: &mut Fake, room: &str, id: &str, parts: &[real::Part], mentions_me: bool) {
    let mut view = real::message(room, id, real::ALICE, "Alice", parts);
    view["mentions_me"] = json!(mentions_me);
    fake.event("message_create", Some(room), Some(real::ALICE), false, view);
}

#[test]
fn the_toast_reads_like_words_not_discord_markup() {
    let mut fake = start();
    let room = real::room(real::GUILD, real::CHANNEL);
    let parts = [
        Text("hey "),
        User { id: real::ME, name: "Me" },
        Text(" look "),
        Emoji { name: "wave", id: real::EMOJI, animated: false },
        Text(" in "),
        Channel { id: real::THREAD, name: "a-thread" },
        Text(" "),
        Role { id: real::ROLE, name: "mods" },
        Text(" "),
        Time { unix: 1_767_225_600, style: "R", shown: "1 Jan" },
    ];
    say(&mut fake, &room, real::MESSAGE, &parts, true);
    let text = fake.last("ui.toast")["text"].as_str().unwrap().to_owned();
    for bad in ["<@", "<:", "<#", "<t:", real::ME, real::EMOJI, real::THREAD, real::ROLE, "discord:"] {
        assert!(!text.contains(bad), "{bad} leaked into the toast: {text}");
    }
    assert!(text.starts_with("Alice in #general: hey "), "{text}");
    // The host's rendered body already names people, channel and day.
    assert!(text.contains("hey @Me look :wave: in #a-thread @mods"), "{text}");
    assert!(!text.contains("someone") && !text.contains("a date"), "{text}");
    fake.assert_clean();
}

#[test]
fn the_click_jumps_to_the_d_message_and_mutes_compare_bare_ids() {
    let mut fake = start();
    let room = real::room(real::GUILD, real::CHANNEL);
    say(&mut fake, &room, real::MESSAGE, &[Text("hi")], true);
    let toast = fake.last("ui.toast");
    fake.input(json!({ "kind": "clicked", "from": "toast", "id": toast["id"] }));
    assert_eq!(fake.last("messages.jump_to"), json!({ "room": room, "message": format!("d:{}", real::MESSAGE) }));
    // A channel muted by its bare id, and a muted server by its bare id, offer nothing.
    fake.clear();
    let thread = real::room(real::GUILD, real::THREAD);
    say(&mut fake, &thread, "1400000000000000002", &[Text("hi")], true);
    assert!(fake.called_with("ui.toast").is_empty(), "muted channel");
    let muted = real::room("1300000000000000099", "1300000000000000010");
    say(&mut fake, &muted, "1400000000000000003", &[Text("hi")], true);
    assert!(fake.called_with("ui.toast").is_empty(), "muted server");
    fake.change(json!({ "muted": false }));
    say(&mut fake, &thread, "1400000000000000004", &[Text("hi")], true);
    assert_eq!(fake.called_with("ui.toast").len(), 1, "Leave out muted off: offered");
    // A DM is always offered, with no channel name; a plain message in a server is not.
    let dm = real::dm_room(real::DM_CHANNEL);
    say(&mut fake, &dm, "1400000000000000005", &[Text("psst")], false);
    assert_eq!(fake.last("ui.toast")["text"], "Alice: psst");
    let before = fake.called_with("ui.toast").len();
    say(&mut fake, &room, "1400000000000000006", &[Text("not for you")], false);
    assert_eq!(fake.called_with("ui.toast").len(), before);
    fake.assert_clean();
}

#[test]
fn raw_tags_still_read_as_the_real_name_channel_and_day() {
    // A body Discord wrote (<@id>, <#id>, <t:..>) names the person asked about
    // with `people.get`, the channel with `rooms.get`, and the day it says.
    let mut fake = start();
    let room = real::room(real::GUILD, real::CHANNEL);
    let mut view = real::message(&room, real::MESSAGE, real::ALICE, "Alice", &[Text("x")]);
    // 12:00 UTC on 1 Jan 2026 is that day in every time zone.
    let raw = format!("hi <@{}> <@1300000000000000077> in <#{}> on <t:1767268800:D>", real::ME, real::THREAD);
    view["body"] = json!(raw);
    view["body_raw"] = json!(raw);
    view["mentions_me"] = json!(true);
    fake.event("message_create", Some(&room), Some(real::ALICE), false, view);
    let text = fake.last("ui.toast")["text"].as_str().unwrap().to_owned();
    assert!(text.ends_with("hi @Mia @user in #general on 1 Jan 2026"), "{text}");
    fake.assert_clean();
}
