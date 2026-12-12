//! Client Side Block in the helper: chosen people's rows are hidden.
use ports_harness::{Fake, ok};
use serde_json::json;

fn plain(d: &serde_json::Value) -> bool {
    ["tree", "annotation", "marks", "hide", "hide_media"].iter().all(|k| d.get(k).is_none())
}

const ADA: &str = "123456789012345678";
const BOB: &str = "223456789012345678";

#[test]
fn listed_people_are_hidden_and_others_are_not() {
    let mut fake = Fake::new("client-side-block").setting("users", json!(format!("{ADA}, 999"))).start();
    let hidden = fake.decorate("discord:1:2", "d:5", &format!("discord:{ADA}"), "hi", false);
    assert_eq!(hidden["hide"], true, "{hidden}");
    assert_eq!(fake.storage["blocked"]["people"][0]["id"], ADA, "typed ids moved into Users To Block");
    assert!(plain(&fake.decorate("discord:1:2", "d:6", &format!("discord:{BOB}"), "hi", false)));
    assert!(plain(&fake.decorate("discord:1:2", "d:7", &format!("discord:{ADA}"), "mine", true)));
    fake.keep_drawings("client-side-block");
    fake.assert_clean();
}

#[test]
fn the_menu_hides_and_unhides_and_servers_can_be_left_out() {
    let mut fake = Fake::new("client-side-block").setting("servers_off", json!("42424242424242424")).start();
    fake.menu("hide", &format!("discord:{BOB}"));
    assert_eq!(fake.storage["blocked"]["people"][0]["id"], BOB);
    assert_eq!(fake.decorate("discord:1:2", "d:1", &format!("discord:{BOB}"), "x", false)["hide"], true);
    assert!(plain(&fake.decorate("discord:42424242424242424:2", "d:2", &format!("discord:{BOB}"), "x", false)));
    assert_eq!(fake.decorate("discord:@me:9", "d:3", &format!("discord:{BOB}"), "x", false)["hide"], true);
    fake.menu("show", &format!("discord:{BOB}"));
    assert!(plain(&fake.decorate("discord:1:2", "d:4", &format!("discord:{BOB}"), "x", false)));
    let listed = fake.command("hidden-people", json!({}));
    assert_eq!(listed["notice"]["text"], "Nobody is hidden");
}

#[test]
fn the_one_menu_row_flips_a_person() {
    let mut fake = Fake::new("client-side-block").start();
    fake.menu("toggle", &format!("discord:{BOB}"));
    assert_eq!(fake.storage["blocked"]["people"][0]["id"], BOB);
    assert!(fake.toasts.last().is_some_and(|t| t.ends_with("is hidden now")), "{:?}", fake.toasts);
    fake.menu("toggle", &format!("discord:{BOB}"));
    assert!(plain(&fake.decorate("discord:1:2", "d:1", &format!("discord:{BOB}"), "x", false)));
    assert!(fake.toasts.last().is_some_and(|t| t.ends_with("shows again")), "{:?}", fake.toasts);
}


#[test]
fn guild_lists_are_picked_by_name() {
    let mut fake = Fake::new("client-side-block")
        .setting("users", json!("123456789012345678"))
        .setting("servers_off", json!("110000000000000010"))
        .answer("servers.list", |_| ok(json!([{ "id": "110000000000000010", "name": "Loud", "muted": false }, { "id": "220000000000000020", "name": "Calm", "icon": "https://cdn.discordapp.com/icons/2/a.png", "muted": false }])))
        .start();
    fake.click("settings.page", "#opened", "");
    let page = ports_harness::words(&fake.slots["settings.page"]);
    assert!(page.contains("Guild Black List") && page.contains("Loud") && page.contains("Guild White List"), "{page}");
    assert!(plain(&fake.decorate("discord:110000000000000010:1", "d:1", "123456789012345678", "hi", false)), "a black-listed guild");
    fake.set_widget("settings.page", "only.pick", "Calm", "");
    fake.click("settings.page", "only.add", "");
    assert_eq!(fake.last("settings.set"), json!({ "key": "servers_only", "value": "220000000000000020" }));
    assert_eq!(fake.decorate("discord:220000000000000020:1", "d:2", "123456789012345678", "hi", false)["hide"], json!(true));
    assert!(plain(&fake.decorate("discord:30:1", "d:3", "123456789012345678", "hi", false)), "not on the white list");
    fake.keep_drawings("client-side-block-page");
    fake.assert_clean();
}

#[test]
fn people_hidden_from_the_menu_before_move_into_the_list() {
    let mut fake = Fake::new("client-side-block").stored("hidden", json!({ (BOB): format!("discord:{BOB}") })).start();
    assert_eq!(fake.storage["blocked"]["people"][0]["id"], BOB);
    assert!(fake.storage.get("hidden").is_none());
    assert_eq!(fake.decorate("discord:1:2", "d:1", &format!("discord:{BOB}"), "x", false)["hide"], true);
    fake.assert_clean();
}
