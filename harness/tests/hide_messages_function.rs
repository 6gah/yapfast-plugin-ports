//! Hide Messages, function pass: ids the host really hands out hide the right row.
use ports_harness::{Fake, real};
use serde_json::json;

fn hidden(fake: &mut Fake, room: &str, item: &str) -> bool {
    fake.decorate(room, item, "Alice", "hi", false)["hide"] == json!(true)
}

#[test]
fn the_menu_and_hover_bar_hide_the_row_the_host_names() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let mut fake = Fake::new("hide-messages").start();
    let other = real::message_id("1400000000000000009");
    assert!(!hidden(&mut fake, &room, &real::message_id(real::MESSAGE)));
    // message menu target = item `d:<snowflake>`
    fake.menu("hide", &real::menu_message(real::MESSAGE));
    assert!(hidden(&mut fake, &room, &real::message_id(real::MESSAGE)), "decorate asks by the same item id");
    assert!(!hidden(&mut fake, &room, &other));
    // hover bar subject = item `d:<snowflake>`
    fake.click("message.actions", "hide", &other);
    assert!(hidden(&mut fake, &room, &other));
    fake.assert_clean();
}

#[test]
fn a_channel_or_dm_is_hidden_by_its_room_id() {
    let channel = real::room(real::GUILD, real::CHANNEL);
    let dm = real::dm_room(real::DM_CHANNEL);
    let mut fake = Fake::new("hide-messages").start();
    fake.menu("hide_room", &channel);
    fake.menu("hide_room", &dm);
    assert!(hidden(&mut fake, &channel, &real::message_id("1")));
    assert!(hidden(&mut fake, &dm, &real::message_id("2")));
    assert!(!hidden(&mut fake, &real::room(real::GUILD, real::THREAD), &real::message_id("3")));
    let count = fake.command("hidden", json!({}))["notice"]["text"].as_str().unwrap().to_owned();
    assert!(count.contains("0 messages and 2 conversations"), "{count}");
    assert!(!count.contains("discord:") && !count.contains("d:"), "{count}");
}

#[test]
fn the_hover_button_setting_and_unhide() {
    let mut fake = Fake::new("hide-messages").setting("hide_popover_button", json!(true)).start();
    assert!(!fake.slots.contains_key("message.actions"), "button off");
    fake.change(json!({ "hide_popover_button": false }));
    assert!(fake.slots.contains_key("message.actions"));
    let room = real::room(real::GUILD, real::CHANNEL);
    fake.menu("hide", &real::menu_message(real::MESSAGE));
    fake.command("unhide", json!({}));
    assert!(!hidden(&mut fake, &room, &real::message_id(real::MESSAGE)));
}
