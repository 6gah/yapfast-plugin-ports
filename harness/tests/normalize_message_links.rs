//! Normalize Message Links in the helper: it does nothing, since Copy Message Link is already discord.com.
use ports_harness::Fake;
use serde_json::json;

#[test]
fn links_you_send_are_left_as_typed() {
    let mut fake = Fake::new("normalize-message-links").start();
    assert_eq!(fake.send("discord:1:2", "look https://ptb.discord.com/channels/1/2/3"), json!("unchanged"));
    let edit = fake.hook("message_pre_edit", json!({ "draft": { "room": "discord:1:2", "body": "https://canary.discord.com/channels/1/2", "attachments": [] } }));
    assert_eq!(edit, json!("unchanged"));
    fake.assert_clean();
}
