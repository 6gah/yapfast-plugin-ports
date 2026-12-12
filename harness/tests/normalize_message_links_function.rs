//! Normalize Message Links on the wire: what Discord gets keeps every other
//! character of what was typed (mentions, `@me` links, emoji) and only loses
//! the ptb./canary. host.
use ports_harness::Fake;
use ports_harness::real;
use serde_json::json;

#[test]
fn only_the_host_changes() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let mut fake = Fake::new("normalize-message-links").start();
    let typed = format!(
        "hey <@{}> @Bob :wave: <t:1767225600:R> https://ptb.discord.com/channels/@me/{}/{} and (https://canary.discord.com/channels/{}/{}/{}?x=1)",
        real::BOB, real::DM_CHANNEL, real::MESSAGE, real::GUILD, real::CHANNEL, real::MESSAGE
    );
    let out = fake.hook("message_pre_send", real::pre_send(&room, &typed, None));
    let body = out["changed"]["draft"]["body"].as_str().unwrap();
    assert_eq!(body, typed.replace("ptb.", "").replace("canary.", ""));
    assert!(body.contains(&format!("https://discord.com/channels/@me/{}/{}", real::DM_CHANNEL, real::MESSAGE)));
    // the draft keeps its reply and room
    assert_eq!(out["changed"]["draft"]["room"], room);
    let reply = fake.hook("message_pre_send", real::pre_send(&room, "https://ptb.discord.com/channels/1/2/3", Some(real::MESSAGE)));
    assert_eq!(reply["changed"]["draft"]["reply_to"], real::menu_message(real::MESSAGE));
}

#[test]
fn edits_use_the_timeline_text_and_the_old_domain_is_a_setting() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let mut fake = Fake::new("normalize-message-links").start();
    let draft = real::pre_edit(&room, &[ports_harness::real::Part::Text("https://discordapp.com/channels/1/2/3")]);
    assert_eq!(fake.hook("message_pre_edit", draft.clone()), json!("unchanged"));
    fake.change(json!({ "old_domain": true }));
    assert_eq!(fake.hook("message_pre_edit", draft)["changed"]["draft"]["body"], "https://discord.com/channels/1/2/3");
}
