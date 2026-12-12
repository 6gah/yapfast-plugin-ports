//! Private Notifications in the helper: the notification hook puts other words in each notification as the level
//! says, a place's own level and the sharing gate decide, and nothing is asked of the app while the hook runs.
use ports_harness::{Fake, denied, ok, pending};
use serde_json::{Value, json};

const ROOM: &str = "discord:10:11";
const OTHER: &str = "discord:20:21";
const DM: &str = "discord:@me:30";
const TITLE: &str = "Ann in #general (Fox Den)";

fn rooms() -> Value {
    ok(json!([
        { "id": ROOM, "name": "general", "network": "discord", "server": "10" },
        { "id": OTHER, "name": "memes", "network": "discord", "server": "20" },
        { "id": DM, "name": "Ann", "network": "discord", "dm": true }
    ]))
}

fn builder() -> ports_harness::Builder {
    Fake::new("private-notifications")
        .answer("rooms.list", |_| rooms())
        .answer("servers.list", |_| pending("later"))
        .answer("voice.state", |_| denied("this account isn't in a call"))
}

fn note(fake: &mut Fake, room: &str) -> Value {
    let direct = room.starts_with("discord:@me");
    let title = if direct { "Ann" } else { TITLE };
    fake.notification(json!({ "room": room, "title": title, "body": "my secret plan", "author_name": "Ann", "direct": direct }))
}

fn shown(outcome: &Value) -> (String, String, bool) {
    let n = &outcome["changed"]["notification"];
    (n["title"].as_str().unwrap_or_default().to_owned(), n["body"].as_str().unwrap_or_default().to_owned(), n["show"].as_bool().unwrap_or(false))
}

fn button(fake: &Fake) -> String {
    fake.slots.get("composer").map(|tree| tree.to_string()).unwrap_or_default()
}

#[test]
fn it_starts_hiding_the_text_and_leaves_the_rest() {
    let mut fake = builder().start();
    let out = note(&mut fake, ROOM);
    assert_eq!(shown(&out), (TITLE.to_owned(), "New message from Ann".to_owned(), true), "{out}");
    assert!(!out.to_string().contains("secret"), "the message is gone: {out}");
    // A DM is the same.
    assert_eq!(shown(&note(&mut fake, DM)), ("Ann".to_owned(), "New message from Ann".to_owned(), true));
    assert!(fake.toasts.is_empty() && fake.notices.is_empty(), "nothing said unasked");
    assert!(button(&fake).contains("shield") && button(&fake).contains("hide the message text") && !button(&fake).contains("danger"), "{}", button(&fake));
    fake.keep_drawings("private-notifications");
    fake.assert_clean();
}

#[test]
fn each_level_hides_more() {
    let mut fake = builder().start();
    fake.change(json!({ "level": "sender" }));
    assert_eq!(shown(&note(&mut fake, ROOM)), ("New message in #general (Fox Den)".to_owned(), "Open Yapfast to read it".to_owned(), true));
    assert_eq!(shown(&note(&mut fake, DM)), ("New message".to_owned(), "Open Yapfast to read it".to_owned(), true), "a DM has no place to name");
    fake.change(json!({ "level": "place" }));
    assert_eq!(shown(&note(&mut fake, ROOM)), ("New message".to_owned(), "Open Yapfast to read it".to_owned(), true));
    fake.change(json!({ "level": "none" }));
    let out = note(&mut fake, ROOM);
    assert_eq!(out["changed"]["notification"]["show"], json!(false), "{out}");
    fake.change(json!({ "level": "show" }));
    assert_eq!(note(&mut fake, ROOM), json!("unchanged"));
    fake.assert_clean();
}

#[test]
fn the_words_are_the_persons_and_never_empty() {
    let mut fake = builder().start();
    fake.change(json!({ "body_text": "Hush, {sender} wrote in {place}", "title_text": "A message" }));
    assert_eq!(shown(&note(&mut fake, ROOM)), ("A message".to_owned(), "Hush, Ann wrote in #general (Fox Den)".to_owned(), true));
    // An empty line shows blank (host-r20).
    fake.change(json!({ "body_text": "", "title_text": "   " }));
    let (title, body, _) = shown(&note(&mut fake, ROOM));
    assert_eq!((title.as_str(), body.as_str()), ("", ""));
    fake.assert_clean();
}

#[test]
fn the_picture_goes_with_the_sender() {
    let mut fake = builder().start();
    assert_eq!(note(&mut fake, ROOM)["changed"]["notification"]["avatar"], true, "Hide the text keeps who");
    fake.change(json!({ "level": "sender" }));
    assert_eq!(note(&mut fake, ROOM)["changed"]["notification"]["avatar"], false);
    fake.change(json!({ "hide_avatar": false }));
    assert_eq!(note(&mut fake, ROOM)["changed"]["notification"]["avatar"], true);
    fake.assert_clean();
}

#[test]
fn other_plugins_toasts_are_hidden_the_same_way() {
    let mut fake = builder().start();
    let toast = |room: &str| {
        json!({ "toast": { "plugin": "io.github.yapfast-ports.toast-notifications", "kind": "toast", "title": "Ann", "text": "my secret plan",
                 "from": "#general (Fox Den)", "avatar": "https://cdn.discordapp.com/avatars/1/a.png", "icon": "", "room": room, "message": "", "sticky": false, "key": "", "show": true } })
    };
    let hidden = fake.hook("toast_pre_show", toast(ROOM));
    let t = &hidden["changed"]["toast"];
    assert_eq!((t["title"].as_str(), t["text"].as_str(), t["avatar"].as_str()), (Some("Ann"), Some("New message from Ann"), Some("https://cdn.discordapp.com/avatars/1/a.png")));
    fake.change(json!({ "level": "place" }));
    let t = fake.hook("toast_pre_show", toast(""))["changed"]["toast"].clone();
    assert_eq!((t["title"].as_str(), t["text"].as_str(), t["avatar"].as_str(), t["from"].as_str()), (Some("New message"), Some("Open Yapfast to read it"), Some(""), Some("")));
    fake.change(json!({ "level": "none" }));
    assert_eq!(fake.hook("toast_pre_show", toast(ROOM))["changed"]["toast"]["show"], false);
    fake.change(json!({ "other_plugins": false }));
    assert!(fake.hook("toast_pre_show", toast(ROOM)).get("unchanged").is_some() || fake.hook("toast_pre_show", toast(ROOM))["changed"].is_null());
    fake.assert_clean();
}

#[test]
fn do_not_disturb_and_show_through_stay_as_they_were() {
    let mut fake = builder().start();
    let held = fake.notification(json!({ "room": ROOM, "title": TITLE, "body": "x", "author_name": "Ann", "dnd": true, "show": false, "quiet": true }));
    let n = &held["changed"]["notification"];
    assert_eq!((n["show"].clone(), n["quiet"].clone()), (json!(false), json!(true)), "this plugin never shows one through");
    let through = fake.notification(json!({ "room": ROOM, "title": TITLE, "body": "x", "author_name": "Ann", "dnd": true, "show": true }));
    assert_eq!(through["changed"]["notification"]["show"], json!(true), "another plugin's show-through stays, private");
    assert_eq!(through["changed"]["notification"]["body"], json!("New message from Ann"));
}

#[test]
fn the_switch_turns_it_off() {
    let mut fake = builder().start();
    fake.change(json!({ "enabled": false }));
    assert_eq!(note(&mut fake, ROOM), json!("unchanged"));
    assert!(button(&fake).contains("danger") && button(&fake).contains("private notifications are off"), "{}", button(&fake));
    fake.change(json!({ "enabled": true }));
    assert_ne!(note(&mut fake, ROOM), json!("unchanged"));
}

#[test]
fn only_while_sharing() {
    let mut fake = builder().start();
    fake.change(json!({ "when": "sharing" }));
    assert_eq!(note(&mut fake, ROOM), json!("unchanged"), "not sharing: Yapfast's own");
    assert!(button(&fake).contains("until you share your screen") && button(&fake).contains("danger"), "{}", button(&fake));
    fake.event("voice_state", Some(ROOM), None, true, json!({ "phase": "connected", "streaming": true, "video": false }));
    assert_eq!(shown(&note(&mut fake, ROOM)).1, "New message from Ann", "sharing: hidden");
    assert!(!button(&fake).contains("danger"), "{}", button(&fake));
    fake.event("voice_state", Some(ROOM), None, true, json!({ "phase": "connected", "streaming": false, "video": true }));
    assert_eq!(note(&mut fake, ROOM), json!("unchanged"), "a camera is not sharing");
    fake.change(json!({ "also_camera": true }));
    assert_eq!(shown(&note(&mut fake, ROOM)).1, "New message from Ann", "unless asked");
    fake.event("voice_state", Some(ROOM), None, true, json!({ "phase": "connected", "streaming": false, "video": false }));
    assert_eq!(note(&mut fake, ROOM), json!("unchanged"));
    fake.assert_clean();
}

#[test]
fn a_stricter_level_while_sharing() {
    let mut fake = builder().start();
    fake.change(json!({ "sharing_level": "place" }));
    assert_eq!(shown(&note(&mut fake, ROOM)).1, "New message from Ann");
    fake.event("voice_state", Some(ROOM), None, true, json!({ "streaming": true }));
    assert_eq!(shown(&note(&mut fake, ROOM)), ("New message".to_owned(), "Open Yapfast to read it".to_owned(), true));
    fake.event("voice_state", Some(ROOM), None, true, json!({}));
    assert_eq!(shown(&note(&mut fake, ROOM)).1, "New message from Ann", "the call ended");
    fake.assert_clean();
}

#[test]
fn already_sharing_when_it_starts() {
    let mut fake = builder().answer("voice.state", |_| ok(json!({ "phase": "connected", "streaming": true, "video": false }))).start();
    fake.change(json!({ "when": "sharing" }));
    assert_eq!(shown(&note(&mut fake, ROOM)).1, "New message from Ann");
}

#[test]
fn a_place_has_its_own_level() {
    let mut fake = builder().start();
    fake.finish("servers.list", ok(json!([{ "id": "10", "name": "Fox Den", "muted": false }, { "id": "20", "name": "Memes", "muted": false }])));
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("Places with their own level") && page.contains("#general · Fox Den") && page.contains("Preview"), "{page}");
    // The Hide all list: Fox Den.
    fake.set_widget("settings.page", "ov.view", "Hide all", "");
    fake.set_widget("settings.page", "ov_place.pick.servers", "Fox Den", "");
    fake.click("settings.page", "ov_place.add.servers", "");
    assert_eq!(fake.storage["ov_place"]["servers"][0]["id"], "10");
    assert_eq!(shown(&note(&mut fake, ROOM)).0, "New message");
    assert_eq!(shown(&note(&mut fake, OTHER)).0, TITLE, "another server keeps the default");
    // One channel of it shows everything: the channel beats the server.
    fake.set_widget("settings.page", "ov.view", "Show all", "");
    fake.set_widget("settings.page", "ov_show.pick.channels", "#general · Fox Den", "");
    fake.click("settings.page", "ov_show.add.channels", "");
    assert_eq!(note(&mut fake, ROOM), json!("unchanged"));
    // A DM, picked by the person's name, is never shown.
    fake.set_widget("settings.page", "ov.view", "Don't show", "");
    fake.set_widget("settings.page", "ov_none.pick.channels", "Ann", "");
    fake.click("settings.page", "ov_none.add.channels", "");
    assert_eq!(note(&mut fake, DM)["changed"]["notification"]["show"], json!(false));
    // A place is on one list: putting #general on Hide text takes it off Show all.
    fake.set_widget("settings.page", "ov.view", "Hide text", "");
    fake.set_widget("settings.page", "ov_text.pick.channels", "#general · Fox Den", "");
    fake.click("settings.page", "ov_text.add.channels", "");
    assert_eq!(fake.storage["ov_show"]["channels"], json!([]));
    assert_eq!(shown(&note(&mut fake, ROOM)).1, "New message from Ann");
    // The only-while-sharing gate holds for places too.
    fake.change(json!({ "when": "sharing" }));
    assert_eq!(note(&mut fake, ROOM), json!("unchanged"));
    fake.change(json!({ "when": "always" }));
    // Start over.
    fake.click("settings.page", "reset", "");
    for key in ["ov_show", "ov_text", "ov_sender", "ov_place", "ov_none"] {
        assert_eq!(fake.storage[key]["servers"], json!([]), "{key}");
        assert_eq!(fake.storage[key]["channels"], json!([]), "{key}");
    }
    assert_eq!(shown(&note(&mut fake, OTHER)).1, "New message from Ann");
    fake.assert_clean();
}

#[test]
fn the_menus_give_a_place_its_next_level() {
    let mut fake = builder().start();
    fake.finish("servers.list", ok(json!([{ "id": "10", "name": "Fox Den", "muted": false }])));
    fake.menu("server", "10");
    assert_eq!(fake.storage["ov_show"]["servers"][0]["id"], "10");
    assert_eq!(fake.storage["ov_show"]["servers"][0]["name"], "Fox Den");
    assert!(fake.toasts.last().is_some_and(|t| t.contains("Fox Den") && t.contains("show everything")), "{:?}", fake.toasts);
    assert_eq!(note(&mut fake, ROOM), json!("unchanged"));
    fake.menu("server", "10");
    assert_eq!(fake.storage["ov_show"]["servers"], json!([]));
    assert_eq!(fake.storage["ov_text"]["servers"][0]["id"], "10");
    for _ in 0..3 {
        fake.menu("server", "10");
    }
    assert_eq!(fake.storage["ov_none"]["servers"][0]["id"], "10");
    assert_eq!(note(&mut fake, ROOM)["changed"]["notification"]["show"], json!(false));
    fake.menu("server", "10");
    assert_eq!(fake.storage["ov_none"]["servers"], json!([]));
    assert!(fake.toasts.last().is_some_and(|t| t.contains("level in settings again")), "{:?}", fake.toasts);
    // A channel and a DM.
    fake.menu("room", ROOM);
    fake.menu("room", DM);
    assert_eq!(fake.storage["ov_show"]["channels"].as_array().map(Vec::len), Some(2));
    fake.assert_clean();
}

#[test]
fn the_button_the_keybind_and_the_command_flip_the_switch() {
    let mut fake = builder().start();
    fake.click("composer", "toggle", "");
    assert_eq!(note(&mut fake, ROOM), json!("unchanged"));
    assert!(fake.toasts.last().is_some_and(|t| t.contains("off")), "{:?}", fake.toasts);
    fake.input(json!({ "kind": "keybind", "action": "toggle" }));
    assert_ne!(note(&mut fake, ROOM), json!("unchanged"));
    let out = fake.command("private-notifications", json!({ "value": false }));
    assert!(out.to_string().contains("off"), "{out}");
    assert_eq!(note(&mut fake, ROOM), json!("unchanged"));
    let out = fake.command("private-notifications", json!({ "value": true, "level": "place" }));
    assert!(out.to_string().contains("on") && out.to_string().contains("everything"), "{out}");
    assert_eq!(shown(&note(&mut fake, ROOM)).0, "New message");
    fake.change(json!({ "show_button": false }));
    assert!(button(&fake).is_empty() || !button(&fake).contains("shield"));
    fake.assert_clean();
}

#[test]
fn it_says_what_it_hid_when_asked() {
    let mut fake = builder().start();
    note(&mut fake, ROOM);
    fake.tick("said");
    assert!(fake.toasts.is_empty(), "off by default");
    fake.change(json!({ "toast": true }));
    note(&mut fake, ROOM);
    fake.tick("said");
    assert!(fake.toasts.last().is_some_and(|t| t.contains("Ann") && t.contains("message")), "{:?}", fake.toasts);
    assert!(!fake.toasts.iter().any(|t| t.contains("secret")), "the words are never repeated: {:?}", fake.toasts);
}

#[test]
fn the_hook_asks_the_app_nothing() {
    let mut fake = builder().start();
    fake.clear();
    note(&mut fake, ROOM);
    note(&mut fake, DM);
    let asked: Vec<String> = fake.methods().into_iter().filter(|m| m != "timers.after").collect();
    assert!(asked.is_empty(), "the hook asked: {asked:?}");
}
