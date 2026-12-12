//! Clear URLs, function test with the real hook shapes: pre_send holds what was
//! typed (`@Name`, `:emoji:`, links possibly in `<...>`), pre_edit holds the
//! timeline text of the message; what comes back is the body the host wires.
use ports_harness::real::{self, Part::*};
use ports_harness::{Fake, http_text};
use serde_json::json;

const DIRTY: &str = "https://example.com/page?ga_source=abc123&keep=1";
const CLEAN: &str = "https://example.com/page?keep=1";

fn run(fake: &mut Fake, hook: &str, room: &str, body: &str) -> String {
    let subject = if hook == "message_pre_send" { real::pre_send(room, body, None) } else { json!({ "draft": { "room": room, "body": body, "attachments": [] } }) };
    let outcome = fake.hook(hook, subject);
    outcome["changed"]["draft"]["body"].as_str().unwrap_or(body).to_owned()
}

#[test]
fn links_are_cleaned_and_everything_around_them_is_left_as_typed() {
    let mut fake = Fake::new("clear-urls").answer("http.fetch", |_| http_text(200, include_str!("../../plugins/clear-urls/rules.json"))).start();
    let room = real::room(real::GUILD, real::CHANNEL);
    let typed = format!("hey @Bob :wave: <@{}> <:cat:{}> {DIRTY} <{DIRTY}> [site]({DIRTY}) ||{DIRTY}||", real::BOB, real::EMOJI);
    let out = run(&mut fake, "message_pre_send", &room, &typed);
    assert!(!out.contains("ga_source"), "{out}");
    assert!(out.contains("hey @Bob :wave: ") && out.contains(&format!("<@{}> <:cat:{}>", real::BOB, real::EMOJI)), "{out}");
    assert_eq!(out.matches(CLEAN).count(), 4, "{out}");
    assert!(out.contains(&format!("<{CLEAN}>")) && out.contains(&format!("[site]({CLEAN})")) && out.contains(&format!("||{CLEAN}||")), "{out}");
    // A message with no link is left alone entirely.
    assert_eq!(fake.hook("message_pre_send", real::pre_send(&room, "hi @Bob :wave:", None)), json!("unchanged"));
    fake.assert_clean();
}

#[test]
fn edits_follow_the_setting_and_the_scope_uses_room_ids() {
    let mut fake = Fake::new("clear-urls").answer("http.fetch", |_| http_text(200, include_str!("../../plugins/clear-urls/rules.json"))).start();
    let room = real::room(real::GUILD, real::CHANNEL);
    let dm = real::dm_room(real::DM_CHANNEL);
    // pre_edit body is the timeline's text of the message being edited.
    let timeline = real::shown_text(&[Text("see "), User { id: real::BOB, name: "Bob" }, Text(&format!(" {DIRTY}"))]);
    let out = run(&mut fake, "message_pre_edit", &room, &timeline);
    assert_eq!(out, format!("see @Bob {CLEAN}"));
    fake.change(json!({ "edits": false }));
    assert_eq!(run(&mut fake, "message_pre_edit", &room, &timeline), timeline);
    assert!(run(&mut fake, "message_pre_send", &dm, DIRTY).contains(CLEAN), "a DM room works the same");
    fake.change(json!({ "skip_code": true }));
    let code = format!("`{DIRTY}` and {DIRTY}");
    let out = run(&mut fake, "message_pre_send", &room, &code);
    assert!(out.starts_with(&format!("`{DIRTY}`")) && out.ends_with(CLEAN), "{out}");
    fake.assert_clean();
}
