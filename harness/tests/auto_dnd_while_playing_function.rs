//! Auto DND While Playing, function test: `game_start`/`game_stop` as the host
//! sends them, `account.me` as the real host answers it (id is the literal
//! "Discord"), and what reaches `discord.set_status`.
use std::cell::RefCell;
use std::rc::Rc;

use ports_harness::real;
use ports_harness::{Fake, ok};
use serde_json::json;

fn boot(status: &str) -> (Fake, Rc<RefCell<String>>) {
    let now = Rc::new(RefCell::new(status.to_owned()));
    let seen = now.clone();
    let fake = Fake::new("auto-dnd-while-playing")
        .answer("account.me", move |_| ok(json!({ "id": real::ACCOUNT_ID, "name": "Me", "username": "me", "status": seen.borrow().clone(), "trusted": true })))
        .start();
    (fake, now)
}

fn set_to(fake: &Fake) -> Vec<String> {
    fake.called_with("discord.set_status").iter().map(|call| call["status"].as_str().unwrap().to_owned()).collect()
}

#[test]
fn a_game_sets_the_status_the_setting_names_and_never_an_id() {
    let (mut fake, now) = boot("online");
    fake.event("game_start", None, None, true, json!({ "name": "Valorant", "started_ms": 1_767_225_600_000u64 }));
    assert_eq!(set_to(&fake), ["dnd"]);
    for call in fake.called_with("discord.set_status") {
        assert_eq!(call.as_object().unwrap().len(), 1, "only the status: {call}");
    }
    fake.clear();
    *now.borrow_mut() = "dnd".into();
    fake.event("game_stop", None, None, true, json!({ "name": "Valorant" }));
    fake.tick("revert");
    assert_eq!(set_to(&fake), ["online"], "back to the one it replaced");
    fake.assert_clean();
}

#[test]
fn invisible_is_left_alone_unless_asked() {
    let (mut fake, _now) = boot("invisible");
    fake.event("game_start", None, None, true, json!({ "name": "Doom", "started_ms": 1 }));
    assert!(set_to(&fake).is_empty(), "Leave Invisible alone is on by default");
    fake.change(json!({ "skip_invisible": false }));
    fake.event("game_stop", None, None, true, json!({ "name": "Doom" }));
    fake.event("game_start", None, None, true, json!({ "name": "Doom", "started_ms": 2 }));
    assert_eq!(set_to(&fake), ["dnd"]);
    fake.assert_clean();
}
