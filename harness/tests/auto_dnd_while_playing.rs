//! Auto DND While Playing in the helper: a game switches the status, the last
//! one closing puts it back, and every setting changes what happens.
use std::cell::RefCell;
use std::rc::Rc;

use ports_harness::{Fake, denied, ok, words};
use serde_json::{Value, json};

fn status_of(current: &Rc<RefCell<String>>) -> impl FnMut(&Value) -> Value + 'static {
    let current = current.clone();
    move |_| ok(json!({ "id": "1", "name": "me", "status": current.borrow().clone() }))
}

fn start(fake: &mut Fake, name: &str) {
    fake.event("game_start", None, None, true, json!({ "name": name, "started_ms": 1 }));
}

fn stop(fake: &mut Fake, name: &str) {
    fake.event("game_stop", None, None, true, json!({ "name": name }));
}

fn boot(current: &str) -> (Fake, Rc<RefCell<String>>) {
    let now = Rc::new(RefCell::new(current.to_owned()));
    let fake = Fake::new("auto-dnd-while-playing").answer("account.me", status_of(&now)).setting("startup_online", json!(false)).start();
    (fake, now)
}

fn set_to(fake: &Fake) -> Vec<String> {
    fake.called_with("discord.set_status").iter().map(|call| call["status"].as_str().unwrap().to_owned()).collect()
}

#[test]
fn a_game_switches_the_status_and_its_end_puts_it_back() {
    let (mut fake, now) = boot("idle");
    start(&mut fake, "Minecraft");
    assert_eq!(set_to(&fake), ["dnd"], "Do Not Disturb by default, at once");
    assert_eq!(fake.storage["saved"], json!("idle"));
    assert!(fake.toasts.iter().any(|t| t.contains("Minecraft") && t.contains("Do Not Disturb")), "{:?}", fake.toasts);
    *now.borrow_mut() = "dnd".into();
    fake.clear();
    start(&mut fake, "Valorant");
    assert!(set_to(&fake).is_empty(), "a second game changes nothing");
    stop(&mut fake, "Minecraft");
    assert!(fake.called_with("timers.after").is_empty(), "another game still runs: no wait begins");
    stop(&mut fake, "Valorant");
    let after = fake.called_with("timers.after");
    assert_eq!(after.len(), 1);
    assert_eq!(after[0]["interval_ms"], 10_000, "{after:?}");
    assert!(set_to(&fake).is_empty(), "the status stays until the wait is over");
    fake.tick("revert");
    assert_eq!(set_to(&fake), ["idle"], "the one before the game");
    assert!(fake.storage.get("switched").is_none() && fake.storage.get("saved").is_none());
    assert!(fake.toasts.iter().any(|t| t.contains("Idle")));
    fake.assert_clean();
}

#[test]
fn no_wait_when_set_to_zero_and_a_fixed_status_after() {
    let (mut fake, now) = boot("online");
    fake.change(json!({ "stop_delay": 0, "after": "invisible", "status": "idle" }));
    start(&mut fake, "Doom");
    assert_eq!(set_to(&fake), ["idle"]);
    *now.borrow_mut() = "idle".into();
    stop(&mut fake, "Doom");
    assert_eq!(set_to(&fake), ["idle", "invisible"], "at once, to the status chosen");
    fake.assert_clean();
}

#[test]
fn coming_back_to_a_game_before_the_wait_ends_keeps_the_status() {
    let (mut fake, now) = boot("online");
    start(&mut fake, "Doom");
    *now.borrow_mut() = "dnd".into();
    stop(&mut fake, "Doom");
    start(&mut fake, "Doom");
    assert!(!fake.called_with("timers.cancel").is_empty(), "the wait is cancelled");
    fake.tick("revert");
    assert_eq!(set_to(&fake), ["dnd"], "the late timer does nothing while a game runs");
    fake.assert_clean();
}

#[test]
fn a_status_you_changed_yourself_is_kept() {
    let (mut fake, now) = boot("online");
    start(&mut fake, "Doom");
    *now.borrow_mut() = "idle".into();
    fake.clear();
    stop(&mut fake, "Doom");
    fake.tick("revert");
    assert!(set_to(&fake).is_empty(), "idle is neither dnd nor online: yours");
    assert!(fake.storage.get("switched").is_none());

    // Off: it is put back over yours.
    let (mut fake, now) = fake_with_manual_off();
    start(&mut fake, "Doom");
    *now.borrow_mut() = "idle".into();
    fake.clear();
    stop(&mut fake, "Doom");
    fake.tick("revert");
    assert_eq!(set_to(&fake), ["online"]);
}

fn fake_with_manual_off() -> (Fake, Rc<RefCell<String>>) {
    let (mut fake, now) = boot("online");
    fake.change(json!({ "keep_manual": false }));
    (fake, now)
}

#[test]
fn already_there_and_invisible_change_nothing() {
    let (mut fake, _) = boot("dnd");
    start(&mut fake, "Doom");
    assert!(set_to(&fake).is_empty(), "already Do Not Disturb");
    assert!(fake.storage.get("switched").is_none());
    stop(&mut fake, "Doom");
    fake.tick("revert");
    assert!(set_to(&fake).is_empty());

    let (mut fake, _) = boot("invisible");
    start(&mut fake, "Doom");
    assert!(set_to(&fake).is_empty(), "Leave Invisible alone is on");
    let (mut fake, _) = boot("invisible");
    fake.change(json!({ "skip_invisible": false }));
    start(&mut fake, "Doom");
    assert_eq!(set_to(&fake), ["dnd"]);
    fake.assert_clean();
}

#[test]
fn a_start_wait_holds_the_switch_back_until_the_timer() {
    let (mut fake, _) = boot("online");
    fake.change(json!({ "start_delay": 3 }));
    start(&mut fake, "Launcher");
    assert!(set_to(&fake).is_empty());
    let after = fake.called_with("timers.after");
    assert_eq!(after[0]["interval_ms"], 3_000);
    stop(&mut fake, "Launcher");
    assert!(!fake.called_with("timers.cancel").is_empty());
    fake.tick("begin");
    assert!(set_to(&fake).is_empty(), "the game is gone: nothing to switch for");
    start(&mut fake, "Doom");
    fake.tick("begin");
    assert_eq!(set_to(&fake), ["dnd"]);
    fake.assert_clean();
}

#[test]
fn the_game_list_decides_which_games_count() {
    let (mut fake, now) = boot("online");
    fake.change(json!({ "games_mode": "allow" }));
    start(&mut fake, "Minecraft");
    assert!(set_to(&fake).is_empty(), "allow list is empty");
    // The page lists it, and a switch puts it on the list.
    fake.click("settings.page", "#opened", "");
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("Minecraft"), "{page}");
    fake.set_widget("settings.page", &format!("game.{}", "Minecraft".bytes().map(|b| format!("{b:02x}")).collect::<String>()), "true", "");
    assert_eq!(fake.storage["listed"], json!(["Minecraft"]));
    start(&mut fake, "minecraft");
    assert_eq!(set_to(&fake), ["dnd"], "names match without case");
    *now.borrow_mut() = "dnd".into();
    stop(&mut fake, "minecraft");
    fake.tick("revert");
    assert_eq!(set_to(&fake), ["dnd", "online"]);

    *now.borrow_mut() = "online".into();
    fake.change(json!({ "games_mode": "block" }));
    fake.clear();
    start(&mut fake, "Minecraft");
    assert!(set_to(&fake).is_empty(), "blocked game");
    start(&mut fake, "Doom");
    assert_eq!(set_to(&fake), ["dnd"]);
    fake.assert_clean();
}

#[test]
fn the_page_adds_a_game_by_name_and_shows_every_setting() {
    let (mut fake, _) = boot("online");
    fake.click("settings.page", "#opened", "");
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("No games yet"), "an empty list says so");
    for key in ["status", "start_delay", "skip_invisible", "after", "stop_delay", "keep_manual", "startup_online", "change_limit", "games_mode", "toast"] {
        assert!(page.contains(&format!("\"{key}\"")), "{key} missing from the page");
    }
    fake.set_widget("settings.page", "add.name", "Hades", "");
    fake.click("settings.page", "add.go", "");
    assert_eq!(fake.storage["listed"], json!(["Hades"]));
    assert!(words(&fake.slots["settings.page"]).contains("Hades"));
    fake.keep_drawings("auto-dnd-while-playing");
    // Off again: gone from the list, still seen? it was never seen, so gone.
    let id = format!("game.{}", "Hades".bytes().map(|b| format!("{b:02x}")).collect::<String>());
    fake.set_widget("settings.page", &id, "false", "");
    assert_eq!(fake.storage["listed"], json!([]));
    fake.assert_clean();
}

#[test]
fn the_toast_can_be_turned_off() {
    let (mut fake, now) = boot("online");
    fake.change(json!({ "toast": false, "stop_delay": 0 }));
    start(&mut fake, "Doom");
    *now.borrow_mut() = "dnd".into();
    stop(&mut fake, "Doom");
    assert_eq!(set_to(&fake), ["dnd", "online"]);
    assert!(fake.toasts.is_empty(), "{:?}", fake.toasts);
    fake.assert_clean();
}

#[test]
fn a_status_that_cannot_be_read_is_taken_as_online() {
    let mut fake = Fake::new("auto-dnd-while-playing").answer("account.me", |_| denied("no")).start();
    start(&mut fake, "Doom");
    assert_eq!(set_to(&fake), ["dnd"]);
    assert_eq!(fake.storage["saved"], json!("online"));
    stop(&mut fake, "Doom");
    fake.tick("revert");
    assert_eq!(set_to(&fake), ["dnd", "online"]);
    fake.assert_clean();
}

#[test]
fn it_starts_with_nothing_and_ignores_empty_names() {
    let (mut fake, _) = boot("online");
    assert!(fake.calls.iter().all(|call| call.method != "discord.set_status"));
    start(&mut fake, "  ");
    stop(&mut fake, "Nothing");
    assert!(set_to(&fake).is_empty());
    fake.assert_clean();
}

#[test]
fn set_online_on_startup_as_betterdiscord_does() {
    let now = Rc::new(RefCell::new("dnd".to_owned()));
    let fake = Fake::new("auto-dnd-while-playing")
        .answer("account.me", status_of(&now))
        .stored("switched", json!(true))
        .stored("saved", json!("idle"))
        .start();
    assert_eq!(set_to(&fake), ["online"], "not online at start: set online");
    assert!(fake.storage.get("switched").is_none(), "a switch from before the restart is forgotten");
    let online = Rc::new(RefCell::new("online".to_owned()));
    let fake = Fake::new("auto-dnd-while-playing").answer("account.me", status_of(&online)).start();
    assert!(set_to(&fake).is_empty(), "already online");
    let fake = Fake::new("auto-dnd-while-playing").answer("account.me", status_of(&now)).setting("startup_online", json!(false)).start();
    assert!(set_to(&fake).is_empty(), "the setting off");
    fake.assert_clean();
}

#[test]
fn only_so_many_automatic_changes_in_ten_minutes() {
    let now = Rc::new(RefCell::new("online".to_owned()));
    let mut fake = Fake::new("auto-dnd-while-playing").answer("account.me", status_of(&now)).setting("change_limit", json!(2)).start();
    for game in ["A", "B", "C"] {
        start(&mut fake, game);
        stop(&mut fake, game);
        fake.tick("revert");
    }
    let sets = set_to(&fake);
    assert_eq!(sets.iter().filter(|s| s.as_str() == "dnd").count(), 2, "{sets:?}");
}

