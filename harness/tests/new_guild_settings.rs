//! New Server Settings in the helper: a joined server is muted.
use ports_harness::Fake;
use serde_json::json;

#[test]
fn a_new_server_is_muted() {
    let mut fake = Fake::new("new-guild-settings").start();
    fake.event("server_join", None, None, true, json!({ "server": "111", "name": "Frogs" }));
    assert_eq!(fake.last("discord.set_mute"), json!({ "room": "111", "muting": "always" }));
    assert!(fake.toasts.iter().any(|t| t.contains("Frogs")));
    fake.keep_drawings("new-guild-settings");
    // The server's menu row mutes a server already joined, the same way.
    fake.menu("apply", "discord:222");
    assert_eq!(fake.last("discord.set_mute"), json!({ "room": "discord:222", "muting": "always" }));
    assert_eq!(fake.called_with("discord.set_mute").len(), 2);
    fake.assert_clean();
}

#[test]
fn it_can_mute_for_a_while_or_not_at_all() {
    let mut fake = Fake::new("new-guild-settings").setting("mute", json!("hour")).start();
    fake.event("server_join", None, None, true, json!({ "server": "1", "name": "A" }));
    assert_eq!(fake.last("discord.set_mute")["muting"], json!({ "minutes": 60 }));
    let mut fake = Fake::new("new-guild-settings").setting("mute", json!("off")).start();
    fake.event("server_join", None, None, true, json!({ "server": "1", "name": "A" }));
    assert!(fake.called_with("discord.set_mute").is_empty());
}
