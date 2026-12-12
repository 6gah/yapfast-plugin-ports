//! Send Timestamps on the wire: `<t:unix:style>` out, and what else is in the
//! draft (mentions, ids, custom emoji, links, existing timestamps) is sent as
//! it was, even with every plain shortcut on.
use ports_harness::real::{self, Part::*};
use ports_harness::{Fake, ok, words};
use serde_json::{Value, json};

const MIDNIGHT: i64 = 1_767_225_600 - 3600;

fn fake_with(settings: &[(&str, Value)]) -> Fake {
    let mut builder = Fake::new("send-timestamps").answer("app.locale", |_| ok(json!({ "locale": "en-GB", "utc_offset_minutes": 60 })));
    for (key, value) in settings {
        builder = builder.setting(key, value.clone());
    }
    builder.start()
}

fn sent(fake: &mut Fake, typed: &str) -> String {
    let room = real::room(real::GUILD, real::CHANNEL);
    let out = fake.hook("message_pre_send", real::pre_send(&room, typed, None));
    out["changed"]["draft"]["body"].as_str().map_or_else(|| typed.to_owned(), str::to_owned)
}

#[test]
fn a_backtick_time_is_a_discord_timestamp_and_the_rest_is_untouched() {
    let mut fake = fake_with(&[]);
    let raw = [User { id: real::BOB, name: "Bob" }, Text(" "), Emoji { name: "wave", id: real::EMOJI, animated: false }, Text(" "), Time { unix: 1_767_225_600, style: "R", shown: "x" }, Text(" https://discord.com/channels/1300000000000000001/1300000000000000002/1400000000000000001")];
    let typed = format!("`18:30` {}", real::raw_text(&raw));
    let body = sent(&mut fake, &typed);
    assert_eq!(body, typed.replace("`18:30`", &format!("<t:{}:t>", MIDNIGHT + 18 * 3600 + 30 * 60)));
    assert!(!body.contains("t:t") && !body.contains("discord:"), "{body}");
}

#[test]
fn with_every_plain_shortcut_on_ids_and_markup_survive() {
    let mut fake = fake_with(&[("plain_shortcuts", json!(true)), ("plain_times", json!(true)), ("plain_dates", json!(true)), ("plain_relative", json!(true))]);
    let raw = [Text("hi "), User { id: real::BOB, name: "Bob" }, Text(" "), Role { id: real::ROLE, name: "Mods" }, Text(" "), Channel { id: real::CHANNEL, name: "general" }, Text(" "), Emoji { name: "wave", id: real::EMOJI, animated: true }, Text(" "), Time { unix: 1_767_225_600, style: "R", shown: "x" }, Text(" https://discord.com/channels/1300000000000000001/1300000000000000002/1400000000000000001 v1.2.3 id 1400000000000000001")];
    let typed = real::raw_text(&raw);
    let body = sent(&mut fake, &typed);
    assert_eq!(body, typed, "nothing in it is a time or a date");
    // And a real plain time still works next to those.
    let body = sent(&mut fake, &format!("{typed} at 17:45"));
    assert!(body.starts_with(&typed), "everything before it is as it was: {body}");
    assert!(body[typed.len()..].starts_with(" at <t:") && body.ends_with('>'), "{body}");
}

#[test]
fn the_picker_inserts_into_the_open_room_with_a_discord_timestamp() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let mut fake = fake_with(&[]);
    fake.click("composer", "open", &room);
    assert!(words(&fake.slots["dialog"]).contains("Timestamp Picker"));
    fake.set_widget("dialog", "date", "2026-12-24", "");
    fake.set_widget("dialog", "time", "18:30", "");
    fake.click("dialog", "fmt.R", "");
    fake.click("dialog", "insert", "");
    let inserted = fake.last("composer.insert");
    assert_eq!(inserted["room"], room);
    let text = inserted["text"].as_str().unwrap();
    let unix = 1_798_070_400 + 18 * 3600 + 30 * 60 - 3600; // 2026-12-24 00:00 UTC + 18:30 at UTC+1
    assert_eq!(text, format!("<t:{unix}:R> "));
    // From a keybind there is no room in the click: the last opened one.
    fake.event("room_selected", Some(&room), None, true, real::room_view(&room, "general"));
    fake.input(json!({ "kind": "keybind", "action": "picker" }));
    assert!(words(&fake.slots["dialog"]).contains("Timestamp Picker"));
}
