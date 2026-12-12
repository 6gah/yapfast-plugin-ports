//! Message Link Tooltip with the real host's shapes: held messages are
//! `d:<snowflake>`, a message from another channel is Discord's raw text and
//! reads as words in the tooltip, never as `<@id>` or `<:name:id>`.
use ports_harness::real::{self, Part::*};
use ports_harness::{Fake, ok};
use serde_json::json;

fn url(guild: &str, channel: &str, message: &str) -> String {
    format!("https://discord.com/channels/{guild}/{channel}/{message}")
}

#[test]
fn a_timeline_message_of_the_open_room_is_found_by_its_link() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let linked = "1400000000000000060";
    let shown = real::timeline_message(&room, &real::message_id(linked), real::BOB, "Bob", &[Text("meet "), User { id: real::ALICE, name: "Alice" }, Text(" at "), Emoji { name: "wave", id: real::EMOJI, animated: false }]);
    let history = json!([shown]);
    let mut fake = Fake::new("message-link-tooltip")
        .answer("rooms.list", { let room = room.clone(); move |_| ok(json!([{ "id": room, "name": "general", "server": real::GUILD, "network": "discord" }])) })
        .answer("messages.history", move |_| ok(history.clone()))
        .start();
    fake.event("room_selected", Some(&room), None, true, json!({}));
    let link = url(real::GUILD, real::CHANNEL, linked);
    let decoration = fake.decorate(&room, &real::message_id(real::MESSAGE), "Alice", &format!("see {link}"), false);
    assert_eq!(decoration["tooltips"][0]["link"], link);
    assert_eq!(decoration["tooltips"][0]["text"], "[#general] Bob: meet @Alice at :wave:", "{decoration}");
}

#[test]
fn a_message_from_another_channel_is_fetched_and_its_raw_text_is_made_readable() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let other = real::room(real::GUILD, "1300000000000000009");
    let linked = "1400000000000000061";
    let live = real::message(&other, linked, real::BOB, "Bob", &[Text("hi "), User { id: real::ALICE, name: "Alice" }, Text(" "), Role { id: real::ROLE, name: "Mods" }, Text(" "), Channel { id: real::CHANNEL, name: "general" }, Text(" "), Emoji { name: "wave", id: real::EMOJI, animated: true }, Text(" "), Time { unix: 1_767_225_600, style: "R", shown: "31 Dec 2025" }]);
    let mut fake = Fake::new("message-link-tooltip").answer("messages.get", move |_| ok(live.clone())).start();
    let link = url(real::GUILD, "1300000000000000009", linked);
    let body = format!("see {link}");
    let first = fake.decorate(&room, &real::message_id(real::MESSAGE), "Alice", &body, false);
    assert!(first["tooltips"][0]["text"].as_str().unwrap().contains("Loading"), "{first}");
    fake.tick("fetch");
    assert_eq!(fake.last("messages.get"), json!({ "room": other, "message": linked }));
    let again = fake.decorate(&room, &real::message_id(real::MESSAGE), "Alice", &body, false);
    let text = again["tooltips"][0]["text"].as_str().unwrap().to_owned();
    assert!(!text.contains("<@") && !text.contains("<#") && !text.contains("<:") && !text.contains("<a:") && !text.contains("<t:"), "raw markup in a tooltip: {text}");
    assert!(text.contains("Bob: hi @Alice"), "{text}");
    assert!(text.contains("@Mods #general :wave:") && (text.contains("2026") || text.contains("31 Dec 2025")), "{text}");
}

#[test]
fn an_own_nonce_row_and_dm_links() {
    let dm = real::dm_room(real::DM_CHANNEL);
    let linked = "1400000000000000062";
    let got = real::message(&dm, linked, real::BOB, "Bob", &[Text("dm text")]);
    let mut fake = Fake::new("message-link-tooltip").answer("messages.get", move |_| ok(got.clone())).start();
    let link = url("@me", real::DM_CHANNEL, linked);
    fake.decorate(&real::room(real::GUILD, real::CHANNEL), &real::message_id(real::MESSAGE), "Alice", &link, false);
    fake.tick("fetch");
    assert_eq!(fake.last("messages.get"), json!({ "room": dm, "message": linked }));
    let again = fake.decorate(&real::room(real::GUILD, real::CHANNEL), &real::message_id(real::MESSAGE), "Alice", &link, false);
    assert!(again["tooltips"][0]["text"].as_str().unwrap().contains("Bob: dm text"), "{again}");
}
