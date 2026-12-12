//! New Server Settings, function pass: `server_join` (server as `discord:<guild>`) and the
//! server menu target mute the server the way `discord.set_mute` takes it.
use ports_harness::{Fake, real};
use serde_json::json;

#[test]
fn a_joined_server_is_muted_by_its_prefixed_id() {
    let mut fake = Fake::new("new-guild-settings").start();
    fake.event("server_join", None, None, false, real::server_join(real::GUILD, "Cool Server"));
    assert_eq!(fake.last("discord.set_mute"), json!({ "room": real::server_id(real::GUILD), "muting": "always" }));
    assert!(fake.called_with("ui.toast").iter().any(|t| t.to_string().contains("Muted Cool Server")), "{:?}", fake.methods());
    fake.change(json!({ "mute": "hour", "toast": false }));
    fake.clear();
    fake.event("server_join", None, None, false, real::server_join(real::GUILD, "Cool Server"));
    assert_eq!(fake.last("discord.set_mute")["muting"], json!({ "minutes": 60 }));
    assert!(fake.called_with("ui.toast").is_empty());
    fake.change(json!({ "mute": "day" }));
    fake.event("server_join", None, None, false, real::server_join(real::GUILD, "x"));
    assert_eq!(fake.last("discord.set_mute")["muting"], json!({ "minutes": 1440 }));
    fake.assert_clean();
}

#[test]
fn never_mutes_nothing_and_the_menu_row_applies() {
    let mut fake = Fake::new("new-guild-settings").setting("mute", json!("off")).start();
    fake.event("server_join", None, None, false, real::server_join(real::GUILD, "S"));
    assert!(fake.called_with("discord.set_mute").is_empty());
    fake.menu("apply", &real::menu_server(real::GUILD));
    assert!(fake.called_with("discord.set_mute").is_empty());
    fake.change(json!({ "mute": "always" }));
    fake.menu("apply", &real::menu_server(real::GUILD));
    assert_eq!(fake.last("discord.set_mute"), json!({ "room": real::server_id(real::GUILD), "muting": "always" }));
    // A server leaving is not a join.
    fake.clear();
    fake.event("server_remove", None, None, false, real::server_join(real::GUILD, "S"));
    assert!(fake.called_with("discord.set_mute").is_empty());
}
