//! Silent Typing in the helper: the typing hook withholds "is typing..." where
//! the switch and the list say so, the button, menu rows, commands and keybinds
//! change that, and the exceptions (a call, a window after sending) show it.
use ports_harness::{Fake, ok, pending, words};
use serde_json::{Value, json};

const ROOM: &str = "discord:10:11";
const OTHER: &str = "discord:20:21";
const DM: &str = "discord:@me:30";

fn rooms() -> Value {
    ok(json!([
        { "id": ROOM, "name": "general", "network": "discord", "server": "10" },
        { "id": OTHER, "name": "memes", "network": "discord", "server": "20" },
        { "id": DM, "name": "Ann", "network": "discord", "dm": true }
    ]))
}

fn fake() -> Fake {
    Fake::new("silent-typing")
        .answer("rooms.list", |_| rooms())
        .answer("servers.list", |_| pending("later"))
        .start()
}

fn open(fake: &mut Fake, room: &str, name: &str) {
    fake.event("room_selected", Some(room), None, true, json!({ "id": room, "name": name }));
}

fn typing(fake: &mut Fake, room: &str) -> Value {
    fake.hook("typing_pre_send", json!({ "typing": { "room": room } }))
}

fn withheld(outcome: &Value) -> bool {
    outcome.to_string().contains("block")
}

/// The last value the plugin wrote to one of its settings.
fn last_set(fake: &Fake, key: &str) -> Value {
    fake.called_with("settings.set").iter().rev().find(|call| call["key"] == key).map(|call| call["value"].clone()).unwrap_or(Value::Null)
}

fn button(fake: &Fake) -> String {
    fake.slots.get("composer").map(|tree| tree.to_string()).unwrap_or_default()
}

#[test]
fn it_starts_with_no_settings_and_hides_typing_everywhere() {
    let mut fake = fake();
    assert!(button(&fake).is_empty() || !button(&fake).contains("pencil"), "no conversation open yet: no button");
    open(&mut fake, ROOM, "general");
    assert!(withheld(&typing(&mut fake, ROOM)), "hidden by default");
    assert!(withheld(&typing(&mut fake, DM)), "DMs too");
    let drawn = button(&fake);
    assert!(drawn.contains(r#""icon":"pencil-off""#) && drawn.contains(r#""tone":"danger""#) && drawn.contains(r#""selected":true"#) && drawn.contains("Typing hidden (here)"), "{drawn}");
    // A message going out is left as it was.
    assert_eq!(fake.send(ROOM, "hi"), json!("unchanged"));
    assert!(fake.toasts.is_empty() && fake.notices.is_empty(), "nothing said unasked");
    fake.keep_drawings("silent-typing");
    fake.assert_clean();
}

#[test]
fn the_master_switch_shows_typing_everywhere() {
    let mut fake = fake();
    open(&mut fake, ROOM, "general");
    fake.change(json!({ "hide": false }));
    assert!(!withheld(&typing(&mut fake, ROOM)));
    let drawn = button(&fake);
    assert!(drawn.contains(r#""icon":"pencil""#) && !drawn.contains("danger") && drawn.contains("hiding is off"), "{drawn}");
    fake.change(json!({ "hide": true }));
    assert!(withheld(&typing(&mut fake, ROOM)));
    fake.assert_clean();
}

#[test]
fn the_page_picks_servers_and_channels_and_both_modes() {
    let mut fake = fake();
    fake.finish("servers.list", ok(json!([{ "id": "10", "name": "Fox Den", "muted": false }, { "id": "20", "name": "Memes", "muted": false }])));
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("settings_form") && page.contains("\"Hiding my typing\"") && page.contains("\"Exceptions\""), "{page}");
    assert!(page.contains("None yet, so your typing is hidden everywhere.") && page.contains("#general · Fox Den") && page.contains("Ann"), "{page}");
    // Except these: the listed server shows typing.
    fake.set_widget("settings.page", "scope.pick.servers", "Fox Den", "");
    fake.click("settings.page", "scope.add.servers", "");
    assert_eq!(fake.storage["scope"]["servers"][0]["id"], "10");
    assert!(!withheld(&typing(&mut fake, ROOM)), "listed: shown");
    assert!(withheld(&typing(&mut fake, OTHER)), "not listed: hidden");
    // A DM picked by its person's name.
    fake.set_widget("settings.page", "scope.pick.channels", "Ann", "");
    fake.click("settings.page", "scope.add.channels", "");
    assert!(!withheld(&typing(&mut fake, DM)));
    // Only in these: the opposite.
    fake.set_widget("settings.page", "scope.mode", "Only in these", "");
    assert!(withheld(&typing(&mut fake, ROOM)));
    assert!(!withheld(&typing(&mut fake, OTHER)));
    assert!(withheld(&typing(&mut fake, DM)));
    // Clear the list: back to hidden everywhere in the first mode.
    fake.set_widget("settings.page", "scope.mode", "Everywhere except these", "");
    fake.click("settings.page", "reset", "");
    assert_eq!(fake.storage["scope"]["servers"], json!([]));
    assert_eq!(fake.storage["scope"]["channels"], json!([]));
    assert!(withheld(&typing(&mut fake, ROOM)));
    fake.assert_clean();
}

#[test]
fn the_button_flips_the_channel_the_server_or_everything() {
    let mut fake = fake();
    fake.finish("servers.list", ok(json!([{ "id": "10", "name": "Fox Den", "muted": false }])));
    open(&mut fake, ROOM, "general");
    // Channel (the default click).
    fake.click("composer", "toggle", ROOM);
    assert_eq!(fake.storage["scope"]["channels"][0]["id"], ROOM);
    assert_eq!(fake.storage["scope"]["channels"][0]["name"], "#general · Fox Den", "named as the page names it");
    assert!(!withheld(&typing(&mut fake, ROOM)));
    assert!(withheld(&typing(&mut fake, OTHER)));
    assert!(button(&fake).contains("Typing visible (this channel)") && !button(&fake).contains("danger") && !button(&fake).contains("selected"), "{}", button(&fake));
    assert!(fake.toasts.last().is_some_and(|t| t.contains("shown in #general")), "{:?}", fake.toasts);
    fake.click("composer", "toggle", ROOM);
    assert_eq!(fake.storage["scope"]["channels"], json!([]));
    assert!(withheld(&typing(&mut fake, ROOM)));
    // Server.
    fake.change(json!({ "click": "server" }));
    fake.click("composer", "toggle", ROOM);
    assert_eq!(fake.storage["scope"]["servers"][0]["name"], "Fox Den");
    assert!(!withheld(&typing(&mut fake, ROOM)) && !withheld(&typing(&mut fake, "discord:10:99")));
    assert!(fake.toasts.last().is_some_and(|t| t.contains("Fox Den")), "{:?}", fake.toasts);
    // With the server listed a channel click says so and changes nothing.
    fake.change(json!({ "click": "channel" }));
    fake.click("composer", "toggle", ROOM);
    assert_eq!(fake.storage["scope"]["channels"], json!([]));
    assert!(fake.toasts.last().is_some_and(|t| t.contains("server")), "{:?}", fake.toasts);
    // Everywhere.
    fake.change(json!({ "click": "global" }));
    fake.click("composer", "toggle", ROOM);
    assert_eq!(last_set(&fake, "hide"), json!(false));
    assert!(!withheld(&typing(&mut fake, OTHER)));
    fake.click("composer", "toggle", ROOM);
    assert_eq!(last_set(&fake, "hide"), json!(true));
    // A DM has no server.
    open(&mut fake, DM, "Ann");
    fake.change(json!({ "click": "server" }));
    fake.click("composer", "toggle", DM);
    assert!(fake.toasts.last().is_some_and(|t| t.contains("no server")), "{:?}", fake.toasts);
    fake.assert_clean();
}

#[test]
fn menus_keybinds_and_the_toast_switch() {
    let mut fake = fake();
    open(&mut fake, ROOM, "general");
    fake.menu("composer_channel", ROOM);
    assert!(!withheld(&typing(&mut fake, ROOM)));
    fake.menu("channel", OTHER);
    assert!(!withheld(&typing(&mut fake, OTHER)), "a channel's own menu names its room");
    fake.menu("composer_server", ROOM);
    assert_eq!(fake.storage["scope"]["servers"][0]["id"], "10");
    fake.menu("server", "20");
    assert!(fake.storage["scope"]["servers"].as_array().unwrap().iter().any(|s| s["id"] == "20"), "a server's menu names the server");
    fake.menu("global", ROOM);
    assert_eq!(last_set(&fake, "hide"), json!(false));
    fake.input(json!({ "kind": "keybind", "action": "toggle" }));
    assert_eq!(last_set(&fake, "hide"), json!(true));
    fake.input(json!({ "kind": "keybind", "action": "toggle_channel" }));
    assert_eq!(fake.storage["scope"]["channels"].as_array().unwrap().iter().filter(|c| c["id"] == ROOM).count(), 0, "the channel entry went");
    assert!(!withheld(&typing(&mut fake, ROOM)), "its server is still listed");
    let said = fake.toasts.len();
    fake.change(json!({ "toast": false }));
    fake.input(json!({ "kind": "keybind", "action": "toggle_server" }));
    assert_eq!(fake.toasts.len(), said, "toast off: silent");
    // The manifest rows exist, with the setting gating the composer ones.
    let menus = fake.manifest["menus"].to_string();
    assert!(menus.contains("composer_menu") && menus.contains(r#""target":"server""#) && menus.contains(r#""target":"group_dm""#), "{menus}");
    fake.assert_clean();
}

#[test]
fn commands() {
    let mut fake = fake();
    open(&mut fake, ROOM, "general");
    let off = fake.command_in("silenttype", json!({ "value": false }), ROOM);
    assert!(off.to_string().contains("Silent typing disabled!"), "{off}");
    assert!(!withheld(&typing(&mut fake, ROOM)));
    let toggled = fake.command_in("silenttype", json!({}), ROOM);
    assert!(toggled.to_string().contains("Silent typing enabled!"), "{toggled}");
    assert!(withheld(&typing(&mut fake, ROOM)));
    let on = fake.command_in("silenttype", json!({ "value": true }), ROOM);
    assert!(on.to_string().contains("enabled"));
    let channel = fake.command_in("silent-typing", json!({ "toggle": "channel" }), ROOM);
    assert!(channel.to_string().contains("shown"), "{channel}");
    assert!(!withheld(&typing(&mut fake, ROOM)));
    let status = fake.command_in("silent-typing", json!({}), ROOM);
    assert!(status.to_string().contains("Typing visible (this channel)"), "{status}");
    let only = fake.command_in("silent-typing", json!({ "hidden_by_default": false }), ROOM);
    assert!(only.to_string().contains("only where the list says"), "{only}");
    assert!(withheld(&typing(&mut fake, ROOM)), "only-list: the listed channel hides");
    assert!(!withheld(&typing(&mut fake, OTHER)));
    fake.command_in("silent-typing", json!({ "hidden_by_default": true, "button": false, "menu": false }), ROOM);
    assert_eq!(last_set(&fake, "show_button"), json!(false));
    assert_eq!(last_set(&fake, "composer_menu"), json!(false));
    assert!(!button(&fake).contains("pencil"), "button gone: {}", button(&fake));
    fake.command_in("silent-typing", json!({ "toggle": "global" }), ROOM);
    assert_eq!(last_set(&fake, "hide"), json!(false));
    fake.assert_clean();
}

#[test]
fn the_call_you_are_in_shows_typing() {
    let mut fake = fake();
    open(&mut fake, ROOM, "general");
    fake.event("voice_state", Some(ROOM), None, true, json!({ "room": ROOM, "name": "Lounge", "people": [] }));
    assert!(withheld(&typing(&mut fake, ROOM)), "off by default");
    fake.change(json!({ "in_voice": true }));
    assert!(!withheld(&typing(&mut fake, ROOM)));
    assert!(withheld(&typing(&mut fake, OTHER)), "another chat");
    assert!(button(&fake).contains("you are in this call"), "{}", button(&fake));
    fake.event("voice_state", None, None, true, json!({ "room": null, "people": [] }));
    assert!(withheld(&typing(&mut fake, ROOM)), "left the call");
    assert!(button(&fake).contains("danger") && button(&fake).contains(r#""selected":true"#));
    fake.assert_clean();
}

#[test]
fn typing_shows_for_a_while_after_you_send() {
    let mut fake = fake();
    open(&mut fake, ROOM, "general");
    fake.change(json!({ "after_servers": 10, "after_dms": 3 }));
    assert!(withheld(&typing(&mut fake, ROOM)), "nothing sent yet");
    assert_eq!(fake.send(ROOM, "hi"), json!("unchanged"));
    assert!(!withheld(&typing(&mut fake, ROOM)), "just sent");
    fake.tick("stamp");
    assert!(!withheld(&typing(&mut fake, ROOM)), "still just sent after the time was read");
    assert_eq!(fake.last("timers.after")["interval_ms"], json!(10_025), "armed for the window's end once the time is read");
    assert!(button(&fake).contains("just sent a message"), "{}", button(&fake));
    assert!(withheld(&typing(&mut fake, OTHER)), "only where you sent");
    fake.clock_ms += 11_000;
    fake.tick("window");
    assert!(withheld(&typing(&mut fake, ROOM)), "ten seconds are over");
    assert!(button(&fake).contains("danger") && button(&fake).contains(r#""selected":true"#), "the button follows: {}", button(&fake));
    // A DM has its own, shorter window.
    assert_eq!(fake.send(DM, "yo"), json!("unchanged"));
    fake.tick("stamp");
    assert!(!withheld(&typing(&mut fake, DM)));
    fake.clock_ms += 4_000;
    fake.tick("window");
    assert!(withheld(&typing(&mut fake, DM)));
    // Off by default: no window.
    fake.change(json!({ "after_servers": 0 }));
    fake.send(ROOM, "again");
    assert!(withheld(&typing(&mut fake, ROOM)));
    fake.assert_clean();
}

#[test]
fn a_failed_call_is_quiet_and_a_button_can_be_left_out() {
    let mut fake = Fake::new("silent-typing").answer("rooms.list", |_| json!({ "error": "no" })).answer("servers.list", |_| json!({ "error": "no" })).setting("show_button", json!(false)).start();
    open(&mut fake, ROOM, "general");
    assert!(!button(&fake).contains("pencil"), "no button: {}", button(&fake));
    assert!(withheld(&typing(&mut fake, ROOM)));
    fake.click("settings.page", "scope.add.channels", "");
    assert!(!words(&fake.slots["settings.page"]).is_empty());
    // A flip with no names loaded still lists the room.
    fake.menu("channel", ROOM);
    assert_eq!(fake.storage["scope"]["channels"][0]["id"], ROOM);
    fake.assert_clean();
}

/// How many times the plugin asked the app for the time.
fn asked_the_time(fake: &Fake) -> usize {
    fake.called_with("app.now").len()
}

#[test]
fn the_hooks_ask_the_app_nothing_so_they_answer_in_time() {
    let mut fake = fake();
    open(&mut fake, ROOM, "general");
    fake.change(json!({ "after_servers": 10, "after_dms": 3 }));
    let calls = fake.calls.len();
    let time = asked_the_time(&fake);
    // Typing hook, no message sent yet: no call of any kind.
    assert!(withheld(&typing(&mut fake, ROOM)));
    assert!(withheld(&typing(&mut fake, DM)));
    assert_eq!(fake.calls.len(), calls, "the typing hook made a call: {:?}", &fake.calls[calls..]);
    // The send hook and the typing hook after it (a window is open) make none either.
    assert_eq!(fake.send(ROOM, "hi"), json!("unchanged"));
    assert!(!withheld(&typing(&mut fake, ROOM)), "just sent");
    assert_eq!(asked_the_time(&fake), time, "no app.now in a hook");
    let hook_calls: Vec<_> = fake.calls[calls..].iter().map(|call| call.method.clone()).collect();
    assert!(hook_calls.iter().all(|method| method == "timers.after"), "a send hook only sets timers: {hook_calls:?}");
    // The time is read after the hook, and the window still ends on time.
    fake.clock_ms += 40;
    fake.tick("stamp");
    assert!(asked_the_time(&fake) > time, "the stamp timer reads the time");
    fake.clock_ms += 10_100;
    fake.tick("window");
    assert!(withheld(&typing(&mut fake, ROOM)), "window over");
    fake.assert_clean();
}

#[test]
fn the_window_timer_follows_the_earliest_end() {
    let mut fake = fake();
    open(&mut fake, ROOM, "general");
    fake.change(json!({ "after_servers": 10 }));
    fake.send(ROOM, "one");
    fake.tick("stamp");
    // Five seconds later a second room: its own timer must not replace the first room's end.
    fake.clock_ms += 5_000;
    fake.send(OTHER, "two");
    fake.tick("stamp");
    assert_eq!(fake.last("timers.after")["interval_ms"], json!(5_025), "armed for the first room's end");
    fake.clock_ms += 5_100;
    fake.tick("window");
    assert!(withheld(&typing(&mut fake, ROOM)), "the first window is over, the clock was read then");
    assert!(!withheld(&typing(&mut fake, OTHER)), "the second is still open");
    assert_eq!(fake.last("timers.after")["interval_ms"], json!(4_925), "then the second's end");
    fake.clock_ms += 5_000;
    fake.tick("window");
    assert!(withheld(&typing(&mut fake, OTHER)));
    fake.assert_clean();
}
