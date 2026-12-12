//! Read All Notifications Button in the helper: the rail button marks servers
//! (and DMs) read, as the settings say.
use ports_harness::{Builder, Fake, ok};
use serde_json::json;

const NAME: &str = "read-all-notifications-button";

fn servers() -> serde_json::Value {
    json!([
        { "id": "1001", "name": "Loud", "muted": false },
        { "id": "1002", "name": "Quiet", "muted": true },
        { "id": "1003", "name": "Games", "muted": false }
    ])
}

fn rooms() -> serde_json::Value {
    json!([
        { "id": "discord:@me:5", "name": "ann", "dm": true },
        { "id": "discord:1001:7", "name": "general", "dm": false },
        { "id": "discord:@me:6", "name": "group", "dm": true }
    ])
}

fn fake() -> Builder {
    Fake::new(NAME).answer("servers.list", |_| ok(servers())).answer("rooms.list", |_| ok(rooms()))
}

fn marked(fake: &Fake) -> Vec<String> {
    fake.called_with("discord.mark_read").iter().map(|call| call["room"].as_str().unwrap().to_owned()).collect()
}

#[test]
fn the_rail_button_marks_every_server_with_no_settings() {
    let mut fake = fake().start();
    fake.menu("read_all", "discord:1:2");
    assert_eq!(marked(&fake), ["1001", "1002", "1003"], "muted servers are marked as Vencord does, DMs are off");
    assert_eq!(fake.toasts.last().unwrap(), "Marked 3 servers read");
    assert!(fake.called_with("messages.send").is_empty());
    fake.assert_clean();
}

#[test]
fn muted_servers_and_dms_follow_their_switches() {
    let mut keeps = fake().setting("muted", json!(false)).start();
    keeps.menu("read_all", "");
    assert_eq!(marked(&keeps), ["1001", "1003"], "muted off: muted servers keep their marks");
    assert_eq!(keeps.toasts.last().unwrap(), "Marked 2 servers read");
    keeps.assert_clean();
    let mut with_dms = fake().setting("dms", json!(true)).start();
    with_dms.menu("read_all", "");
    assert_eq!(marked(&with_dms), ["1001", "1002", "1003", "discord:@me:5", "discord:@me:6"]);
    assert_eq!(with_dms.toasts.last().unwrap(), "Marked 3 servers and 2 conversations read");
    with_dms.assert_clean();
}

#[test]
fn servers_off_leaves_only_dms() {
    let mut fake = fake().setting("servers", json!(false)).setting("dms", json!(true)).start();
    fake.menu("read_all", "");
    assert_eq!(marked(&fake), ["discord:@me:5", "discord:@me:6"]);
    assert!(fake.called_with("servers.list").is_empty());
    assert_eq!(fake.toasts.last().unwrap(), "Marked 2 conversations read");
}

#[test]
fn both_off_says_so_and_marks_nothing() {
    let mut fake = fake().setting("servers", json!(false)).start();
    fake.menu("read_all", "");
    assert!(marked(&fake).is_empty());
    assert!(fake.toasts.last().unwrap().starts_with("Nothing to mark"));
}

#[test]
fn the_server_list_leaves_out_or_lets_in() {
    let mut fake = fake().setting("scope_mode", json!("leave_out")).setting("servers_off", json!(["discord:1001"])).start();
    fake.menu("read_all", "");
    assert_eq!(marked(&fake), ["1002", "1003"]);
    let mut fake = fake_only();
    fake.menu("read_all", "");
    assert_eq!(marked(&fake), ["1002", "1003"]);
}

fn fake_only() -> Fake {
    fake().setting("scope_mode", json!("only")).setting("servers_only", json!(["discord:1003", "discord:1002"])).start()
}

#[test]
fn only_with_an_empty_list_marks_nothing() {
    let mut fake = fake().setting("scope_mode", json!("only")).start();
    fake.menu("read_all", "");
    assert!(marked(&fake).is_empty());
    assert_eq!(fake.toasts.last().unwrap(), "Nothing to mark");
}

#[test]
fn asking_first_waits_for_the_yes() {
    let mut fake = fake().setting("confirm", json!(true)).start();
    fake.menu("read_all", "");
    assert!(marked(&fake).is_empty(), "nothing before the yes");
    assert!(ports_harness::words(&fake.slots["dialog"]).contains("Mark everything read?"));
    fake.click("dialog", "ask.cancel", "");
    assert!(marked(&fake).is_empty());
    fake.menu("read_all", "");
    fake.click("dialog", "ask.ok", "");
    assert_eq!(marked(&fake), ["1001", "1002", "1003"]);
    fake.keep_drawings("read-all-notifications-button");
    fake.assert_clean();
}

#[test]
fn the_command_picks_what_to_mark_and_the_report_can_be_off() {
    let mut fake = fake().setting("report", json!(false)).start();
    fake.command("read-all", json!({ "what": "dms" }));
    assert_eq!(marked(&fake), ["discord:@me:5", "discord:@me:6"]);
    fake.command("read-all", json!({ "what": "all" }));
    assert_eq!(&marked(&fake)[2..], ["1001", "1002", "1003", "discord:@me:5", "discord:@me:6"], "all includes muted");
    fake.command("read-all", json!({}));
    assert!(fake.toasts.is_empty(), "{:?}", fake.toasts);
}

#[test]
fn a_failed_list_is_quiet_and_says_so_once() {
    // No answer for servers.list: the helper's default is not a list.
    let mut fake = Fake::new(NAME).start();
    fake.menu("read_all", "");
    assert!(marked(&fake).is_empty());
    assert_eq!(fake.toasts.len(), 1, "{:?}", fake.toasts);
    assert!(fake.toasts[0].starts_with("Couldn't mark"));
}

#[test]
fn a_refused_mark_is_reported() {
    let mut fake = fake().answer("discord.mark_read", |_| ports_harness::denied("no")).start();
    fake.menu("read_all", "");
    assert!(fake.toasts.last().unwrap().starts_with("Couldn't mark everything read"));
}
