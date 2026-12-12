//! Ghosted in the helper: a DM whose last message is someone else's marks the plugin's rail button,
//! your own message or Unghost takes it back, the button's press lists the ghosts, and each setting
//! changes what is drawn.
use ports_harness::real::{self, AT, Part};
use ports_harness::{Fake, ok};
use serde_json::{Value, json};

const DM: &str = "discord:@me:1300000000000000004";
const DM2: &str = "discord:@me:1300000000000000010";
const SERVER: &str = "discord:1300000000000000001:1300000000000000002";
const DAY: u64 = 86_400_000;

fn fake() -> Fake {
    Fake::new("ghosted").start()
}

fn said(fake: &mut Fake, room: &str, from: &str, name: &str, text: &str) {
    said_at(fake, room, from, name, text, AT, false);
}

fn said_at(fake: &mut Fake, room: &str, from: &str, name: &str, text: &str, at: u64, bot: bool) {
    let mut view = real::message(room, real::MESSAGE, from, name, &[Part::Text(text)]);
    view["at"] = json!(at);
    view["author"]["bot"] = json!(bot);
    fake.event("message_create", Some(room), Some(from), from == real::ME, view);
}

fn button(fake: &Fake) -> Value {
    fake.place("rail_item", "ghosts").cloned().expect("the button is marked")
}

fn badge(fake: &Fake) -> String {
    button(fake)["badges"][0]["text"].as_str().unwrap_or_default().to_owned()
}

fn tip(fake: &Fake) -> String {
    button(fake)["tooltip"].as_str().unwrap_or_default().to_owned()
}

#[test]
fn starts_with_the_button_off_the_rail_and_no_calls_of_its_own() {
    let fake = fake();
    assert_eq!(button(&fake)["hidden"], true);
    assert!(button(&fake)["badges"].as_array().is_none_or(Vec::is_empty));
    assert!(fake.called_with("messages.send").is_empty());
    fake.assert_clean();
}

#[test]
fn an_unanswered_dm_is_counted_and_named_until_you_answer() {
    let mut fake = fake();
    said(&mut fake, DM, real::ALICE, "Alice", "hello there");
    assert_eq!(badge(&fake), "1");
    assert_eq!(tip(&fake), "Alice");
    assert_ne!(button(&fake)["unread"], true, "no question mark, no dot");
    said(&mut fake, DM2, real::BOB, "Bob", "hi");
    assert_eq!(badge(&fake), "2");
    assert_eq!(tip(&fake), "Alice, Bob");
    // a second message of Alice's is the same ghost
    said(&mut fake, DM, real::ALICE, "Alice", "you there");
    assert_eq!(badge(&fake), "2");
    // your reply clears that DM only
    said(&mut fake, DM, real::ME, "me", "yes!");
    assert_eq!(badge(&fake), "1");
    assert_eq!(tip(&fake), "Bob");
    said(&mut fake, DM2, real::ME, "me", "hey");
    assert_eq!(button(&fake)["hidden"], true, "nobody waiting: the ghost goes");
    assert!(button(&fake)["badges"].as_array().is_none_or(Vec::is_empty));
    fake.assert_clean();
}

#[test]
fn servers_and_the_outside_world_are_not_dms() {
    let mut fake = fake();
    said(&mut fake, SERVER, real::ALICE, "Alice", "anyone?");
    assert_eq!(button(&fake)["hidden"], true);
    fake.assert_clean();
}

#[test]
fn a_question_lights_the_dot_and_an_edit_can_take_it_away() {
    let mut fake = fake();
    said(&mut fake, DM, real::ALICE, "Alice", "are you there?");
    assert_eq!(button(&fake)["unread"], true);
    let mut view = real::message(DM, real::MESSAGE, real::ALICE, "Alice", &[Part::Text("are you there")]);
    view["at"] = json!(AT);
    fake.event("message_update", Some(DM), Some(real::ALICE), false, view);
    assert_ne!(button(&fake)["unread"], true);
    // with the setting off a question stays quiet
    let mut off = Fake::new("ghosted").setting("question_dot", json!(false)).start();
    said(&mut off, DM, real::ALICE, "Alice", "why?");
    assert_ne!(button(&off)["unread"], true);
    assert_eq!(badge(&off), "1");
}

#[test]
fn bots_are_left_out_unless_asked_for() {
    let mut fake = fake();
    said_at(&mut fake, DM, real::ALICE, "Botty", "beep", AT, true);
    assert_eq!(button(&fake)["hidden"], true);
    let mut with = Fake::new("ghosted").setting("ignore_bots", json!(false)).start();
    said_at(&mut with, DM, real::ALICE, "Botty", "beep", AT, true);
    assert_eq!(badge(&with), "1");
    // a bot writing last takes a human's ghost away: its message is the last one
    said(&mut with, DM2, real::BOB, "Bob", "hi");
    assert_eq!(badge(&with), "2");
}

#[test]
fn chosen_people_never_ghost() {
    let mut fake = Fake::new("ghosted").setting("exempt_people", json!([real::ALICE])).start();
    said(&mut fake, DM, real::ALICE, "Alice", "hi");
    assert_eq!(button(&fake)["hidden"], true);
    said(&mut fake, DM2, real::BOB, "Bob", "hi");
    assert_eq!(tip(&fake), "Bob");
}

#[test]
fn old_messages_stop_counting_and_a_timer_checks_while_there_are_ghosts() {
    let mut fake = Fake::new("ghosted").setting("max_inactive", json!("86400000")).start();
    said(&mut fake, DM, real::ALICE, "Alice", "hi");
    assert_eq!(badge(&fake), "1");
    fake.clock_ms += 2 * DAY;
    fake.tick("expire");
    assert_eq!(button(&fake)["hidden"], true);
    // a message older than the limit never counts at all
    fake.clock_ms += DAY;
    let old = fake.clock_ms - 3 * DAY;
    said_at(&mut fake, DM2, real::BOB, "Bob", "long ago", old, false);
    assert_eq!(button(&fake)["hidden"], true);
    fake.assert_clean();
}

#[test]
fn the_tooltip_counts_past_five_and_can_stay_unnamed() {
    let mut fake = fake();
    for n in 0..6u32 {
        let room = format!("discord:@me:13000000000000001{n:02}");
        said(&mut fake, &room, &format!("12061664574156390{n:02}"), &format!("P{n}"), "hi");
    }
    assert_eq!(tip(&fake), "6 Ghosted Users");
    assert_eq!(badge(&fake), "6");
    let mut quiet = Fake::new("ghosted").setting("tooltip_names", json!(false)).start();
    said(&mut quiet, DM, real::ALICE, "Alice", "hi");
    assert_eq!(tip(&quiet), "1 Ghosted Users");
}

#[test]
fn badge_and_icon_settings_change_the_button() {
    let mut fake = Fake::new("ghosted").setting("badge", json!(false)).setting("icon", json!("bell")).start();
    said(&mut fake, DM, real::ALICE, "Alice", "hi");
    assert!(button(&fake)["badges"].as_array().is_none_or(Vec::is_empty));
    assert_eq!(button(&fake)["icon"], "bell");
    assert_eq!(tip(&fake), "Alice");
}

#[test]
fn the_button_opens_a_list_with_open_and_clear() {
    let mut fake = fake();
    said(&mut fake, DM, real::ALICE, "Alice", "hello?");
    said(&mut fake, DM2, real::BOB, "Bob", "hi");
    fake.menu("ghosts", "");
    let tree = fake.slots["dialog"].clone();
    fake.keep_drawings("ghosted");
    let text = tree.to_string();
    assert!(text.contains("Ghosted Users (2)") && text.contains("Alice") && text.contains("Bob") && text.contains("Asked something"), "{text}");
    fake.click("dialog", &format!("clear.{}", real::DM_CHANNEL), "");
    assert_eq!(tip(&fake), "Bob");
    assert!(fake.slots["dialog"].to_string().contains("Ghosted Users (1)"));
    fake.click("dialog", "open.1300000000000000010", "");
    assert_eq!(fake.called_with("discord.open_room").last().unwrap()["room"], DM2);
    assert!(!fake.slots.contains_key("dialog"));
    fake.menu("ghosts", "");
    fake.click("dialog", "clear_all", "");
    assert_eq!(button(&fake)["hidden"], true);
    assert!(fake.slots["dialog"].to_string().contains("No ghosts here!"));
    fake.click("dialog", "close", "");
    assert!(!fake.slots.contains_key("dialog"));
    fake.assert_clean();
}

#[test]
fn unghost_from_a_dms_menu() {
    let mut fake = fake();
    said(&mut fake, DM, real::ALICE, "Alice", "hi");
    fake.menu("unghost", DM);
    assert_eq!(button(&fake)["hidden"], true);
    assert_eq!(fake.toasts.last().unwrap(), "Unghosted");
    fake.menu("unghost", DM);
    assert!(fake.toasts.last().unwrap().starts_with("Nobody is waiting"));
    // they write again: a ghost again
    said(&mut fake, DM, real::ALICE, "Alice", "hello??");
    assert_eq!(badge(&fake), "1");
    fake.assert_clean();
}

#[test]
fn ghosts_survive_a_restart() {
    let mut first = fake();
    said(&mut first, DM, real::ALICE, "Alice", "hi");
    let kept = first.storage["ghosts"].clone();
    let second = Fake::new("ghosted").stored("ghosts", kept).start();
    assert_eq!(badge(&second), "1");
    assert_eq!(tip(&second), "Alice");
}

#[test]
fn the_indicator_switch_takes_the_button_away() {
    let mut fake = Fake::new("ghosted").setting("show_indicator", json!(false)).start();
    said(&mut fake, DM, real::ALICE, "Alice", "hi");
    assert_eq!(button(&fake)["hidden"], true);
    let mut shown = Fake::new("ghosted").start();
    said(&mut shown, DM, real::ALICE, "Alice", "hi");
    assert_ne!(button(&shown)["hidden"], true);
}

#[test]
fn group_dms_are_left_out_when_asked() {
    let mut fake = Fake::new("ghosted")
        .setting("exclude_groups", json!(true))
        .answer("rooms.get", |asked| ok(json!({ "id": asked["room"], "name": "Gang", "network": "discord", "dm": true, "group": asked["room"] == DM2 })))
        .start();
    said(&mut fake, DM2, real::BOB, "Bob", "hi all");
    assert_eq!(button(&fake)["hidden"], true, "a group chat does not count");
    said(&mut fake, DM, real::ALICE, "Alice", "hi");
    assert_eq!(badge(&fake), "1");
    assert_eq!(tip(&fake), "Alice");
    fake.assert_clean();
}
