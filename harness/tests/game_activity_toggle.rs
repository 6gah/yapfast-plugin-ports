//! Game Activity Toggle in the helper: a button over the account shows or
//! hides your game, lit red while hidden; keys, the menu row and the page's
//! buttons do the same; sounds follow their settings; the state is kept.
use ports_harness::{Fake, denied, words};
use serde_json::json;

fn keybind(fake: &mut Fake, action: &str) {
    fake.input(json!({ "kind": "keybind", "action": action }));
}

/// Discord's own sounds asked for by name (`audio.play_builtin`).
fn played(fake: &Fake) -> usize {
    fake.called_with("audio.play_builtin").len()
}

fn sets(fake: &Fake) -> Vec<bool> {
    fake.called_with("discord.set_activity").iter().map(|c| c["enabled"].as_bool().unwrap()).collect()
}

#[test]
fn the_button_shows_and_hides_your_game_and_turns_red() {
    let mut fake = Fake::new("game-activity-toggle").start();
    let tree = fake.slots["account.panel"].to_string();
    assert!(tree.contains("\"gamepad\"") && tree.contains("Disable Game Activity") && !tree.contains("danger"), "{tree}");
    assert!(!fake.slots.contains_key("voice.panel") && !fake.slots.contains_key("call.actions"));
    assert!(sets(&fake).is_empty(), "nothing asked at start-up");
    // Over the account the button sits at the strip's end, above mute and deafen.
    assert_eq!(fake.slots["account.panel"]["rows"][0]["cells"][0]["end"], json!(true), "{tree}");
    fake.input(json!({ "kind": "widget", "slot": "settings.page", "id": "#opened", "value": "", "subject": "" }));
    fake.keep_drawings("game-activity-toggle");

    fake.click("account.panel", "toggle", "");
    assert_eq!(sets(&fake), vec![false]);
    let tree = fake.slots["account.panel"].to_string();
    assert!(tree.contains("Enable Game Activity") && tree.contains("\"tone\":\"danger\"") && tree.contains("\"selected\":true"), "{tree}");
    assert_eq!(fake.storage["shown"], json!(false));
    // Discord's own sound by name, at the original's 0.4 (asked as 63: Yapfast squares a volume).
    assert_eq!(fake.last("audio.play_builtin"), json!({ "sound": "stream_ended", "volume": 63 }));
    assert!(fake.toasts.is_empty(), "no notice unless asked: {:?}", fake.toasts);
    let hidden = fake.slots["account.panel"].clone();
    ports_harness::tree_fits(&hidden).unwrap();

    fake.click("account.panel", "toggle", "");
    assert_eq!(sets(&fake), vec![false, true]);
    assert_eq!(fake.last("audio.play_builtin"), json!({ "sound": "stream_started", "volume": 63 }));
    assert!(fake.slots["account.panel"].to_string().contains("Disable Game Activity"));
    assert_eq!(fake.storage["shown"], json!(true));
    fake.assert_clean();
}

#[test]
fn keys_menu_row_and_page_buttons_all_set_the_state() {
    let mut fake = Fake::new("game-activity-toggle").setting("show_item", json!(true)).start();
    keybind(&mut fake, "disable");
    keybind(&mut fake, "disable");
    keybind(&mut fake, "enable");
    keybind(&mut fake, "toggle");
    keybind(&mut fake, "nonsense");
    assert_eq!(sets(&fake), vec![false, false, true, false]);
    fake.menu("toggle", "me");
    assert_eq!(sets(&fake), vec![false, false, true, false, true]);
    // The manifest's menu row is only for yourself and only when asked for.
    let menu = &fake.manifest["menus"][0];
    assert_eq!(menu["target"], "user");
    assert_eq!(menu["when"]["own"], true);
    assert_eq!(menu["when"]["setting"]["setting"], "show_item");

    fake.input(json!({ "kind": "widget", "slot": "settings.page", "id": "#opened", "value": "", "subject": "" }));
    let page = fake.slots["settings.page"].to_string();
    for caption in ["Button", "Feedback", "When Yapfast starts", "State", "Show my game", "Hide my game", "shown, as far as"] {
        assert!(page.contains(caption), "{caption}: {page}");
    }
    fake.click("settings.page", "page.hide", "");
    assert_eq!(sets(&fake).last(), Some(&false));
    assert!(words(&fake.slots["settings.page"]).contains("hidden, as far as"), "{}", words(&fake.slots["settings.page"]));
    ports_harness::tree_fits(&fake.slots["settings.page"]).unwrap();
    fake.assert_clean();
}

#[test]
fn places_icon_glow_and_the_button_can_all_change() {
    for (place, slot) in [("voice", "voice.panel"), ("call", "call.actions")] {
        let mut fake = Fake::new("game-activity-toggle").setting("place", json!(place)).start();
        assert!(fake.slots.contains_key(slot) && fake.slots.len() == 1, "{place}: {:?}", fake.slots.keys());
        fake.click(slot, "toggle", "");
        assert!(fake.slots[slot].to_string().contains("Enable Game Activity"));
        fake.assert_clean();
    }
    let mut fake = Fake::new("game-activity-toggle").setting("icon", json!("eye")).setting("glow", json!(false)).start();
    assert!(fake.slots["account.panel"].to_string().contains("\"eye\""));
    fake.click("account.panel", "toggle", "");
    let tree = fake.slots["account.panel"].to_string();
    assert!(tree.contains("\"eye-off\"") && !tree.contains("danger") && tree.contains("\"selected\":true"), "{tree}");
    fake.assert_clean();

    let fake = Fake::new("game-activity-toggle").setting("show_button", json!(false)).start();
    assert!(fake.slots.is_empty(), "{:?}", fake.slots.keys());
}

#[test]
fn sounds_and_notices_follow_their_settings() {
    let mut fake = Fake::new("game-activity-toggle")
        .setting("play_disable", json!(false))
        .setting("enable_sound", json!("user_join"))
        .setting("volume", json!(75))
        .setting("notice", json!(true))
        .start();
    keybind(&mut fake, "disable");
    assert_eq!(played(&fake), 0, "the disable sound is off");
    assert_eq!(fake.toasts.last().unwrap(), "Game activity hidden");
    keybind(&mut fake, "enable");
    assert_eq!(fake.last("audio.play_builtin"), json!({ "sound": "user_join", "volume": 87 }), "the enable sound is asked for");
    assert_eq!(fake.toasts.last().unwrap(), "Game activity shown");

    let mut quiet = Fake::new("game-activity-toggle").setting("volume", json!(0)).start();
    keybind(&mut quiet, "disable");
    assert_eq!(played(&quiet), 0, "volume 0 is silence");
    let mut off = Fake::new("game-activity-toggle").setting("play_enable", json!(false)).start();
    keybind(&mut off, "disable");
    keybind(&mut off, "enable");
    assert_eq!(played(&off), 1, "only the disable sound is asked for");
    off.assert_clean();
    quiet.assert_clean();
    fake.assert_clean();
}

#[test]
fn the_last_choice_is_kept_and_sent_again_at_start() {
    let fake = Fake::new("game-activity-toggle").stored("shown", json!(false)).start();
    assert_eq!(sets(&fake), vec![false], "put back as it was left");
    assert!(fake.slots["account.panel"].to_string().contains("Enable Game Activity"));
    fake.assert_clean();

    let fake = Fake::new("game-activity-toggle").stored("shown", json!(false)).setting("restore", json!(false)).start();
    assert!(sets(&fake).is_empty());
    assert!(fake.slots["account.panel"].to_string().contains("Enable Game Activity"), "still drawn as left");
    fake.assert_clean();

    let fake = Fake::new("game-activity-toggle").stored("shown", json!(true)).start();
    assert!(sets(&fake).is_empty(), "shown is Discord's own start");
    fake.assert_clean();
}

#[test]
fn a_refused_call_puts_the_button_back() {
    let mut fake = Fake::new("game-activity-toggle")
        .answer("discord.set_activity", |_| denied("not now"))
        .start();
    fake.click("account.panel", "toggle", "");
    assert!(fake.slots["account.panel"].to_string().contains("Disable Game Activity"), "back to shown");
    assert_eq!(fake.storage["shown"], json!(true));
    assert!(fake.toasts.last().unwrap().contains("not now"), "{:?}", fake.toasts);
    fake.assert_clean();
}

#[test]
fn the_glow_is_offered_only_where_it_can_be_drawn() {
    let fake = Fake::new("game-activity-toggle").start();
    let glow = fake.manifest["settings"].as_array().unwrap().iter().find(|s| s["key"] == "glow").unwrap().clone();
    let keys: Vec<&str> = fake.manifest["settings"].as_array().unwrap().iter().map(|s| s["key"].as_str().unwrap()).collect();
    assert!(keys.iter().position(|k| *k == "place") < keys.iter().position(|k| *k == "glow"), "a `when` names an earlier key");
    assert_eq!(glow["when"]["show"], json!([{ "setting": "show_button", "is": true }, { "setting": "place", "not": "call" }]));

    // In a call's controls the hidden state is the lit wash only; no tone is asked of a host that ignores it.
    let mut call = Fake::new("game-activity-toggle").setting("place", json!("call")).start();
    call.click("call.actions", "toggle", "");
    let lit = call.slots["call.actions"].to_string();
    assert!(lit.contains("\"selected\":true") && !lit.contains("tone"), "{lit}");
    // The other places keep their button where it was, not pushed to an end.
    let mut voice = Fake::new("game-activity-toggle").setting("place", json!("voice")).start();
    voice.click("voice.panel", "toggle", "");
    assert!(voice.slots["voice.panel"].to_string().contains("\"tone\":\"danger\"") && !voice.slots["voice.panel"].to_string().contains("\"end\""));
    call.assert_clean();
    voice.assert_clean();
}
