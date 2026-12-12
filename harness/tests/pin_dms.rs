//! Pin DMs in the helper: the Pin DM window pins a DM into a category (storage, ui.mark_row order and badge), a second
//! category and a move reorder them, the row's Unpin and fold buttons act, and the switches fold the rest away.
use ports_harness::{Fake, ok, words};
use serde_json::{Value, json};

const ANN: &str = "discord:@me:101";
const BOB: &str = "discord:@me:102";
const CY: &str = "discord:@me:103";
const CREW: &str = "discord:@me:104";

fn builder() -> ports_harness::Builder {
    Fake::new("pin-dms")
        .answer("rooms.list", |_| {
            ok(json!([
                { "id": ANN, "name": "Ann", "dm": true },
                { "id": BOB, "name": "Bob", "dm": true, "mentions": 3 },
                { "id": CY, "name": "Cy", "dm": true },
                { "id": CREW, "name": "Crew", "dm": true, "group": true },
                { "id": "discord:1:2", "name": "general" },
            ]))
        })
        .answer("messages.history", |_| ok(json!([])))
}

fn mark(fake: &Fake, room: &str) -> Option<Value> {
    fake.called_with("ui.mark_row").into_iter().rfind(|mark| mark["room"] == json!(room))
}

fn pin_bob_into_a_new_category(fake: &mut Fake) {
    fake.menu("pin", BOB);
    let dialog = words(&fake.slots["dialog"]);
    assert!(dialog.contains("Pin DM") && dialog.contains("Bob") && dialog.contains("Add category"), "{dialog}");
    fake.click("dialog", "new", "");
    assert!(words(&fake.slots["dialog"]).contains("New Category"));
    fake.set_widget("dialog", "name", "Friends", "");
    fake.set_widget("dialog", "colour", "#12", "");
    fake.set_widget("dialog", "colour", "#00ff00", "");
    fake.click("dialog", "save", "");
}

#[test]
fn the_menu_pins_a_dm_into_a_new_category() {
    let mut fake = builder().start();
    assert!(fake.called_with("ui.mark_row").is_empty(), "nothing is pinned yet");
    pin_bob_into_a_new_category(&mut fake);
    assert_eq!(fake.storage["categories"][0]["name"], "Friends");
    assert_eq!(fake.storage["categories"][0]["colour"], "#00ff00");
    assert_eq!(fake.storage["categories"][0]["dms"], json!([BOB]));
    let bob = mark(&fake, BOB).expect("Bob's row is marked");
    assert_eq!(bob["order"], 0);
    assert_eq!(bob["section"], "Friends", "the category is a heading on the DM home (host-r20)");
    assert_eq!(bob["section_colour"], "#00ff00", "the heading in the category's colour");
    assert_eq!(bob["badges"][0]["text"], "1", "the count; the heading names the category");
    assert_eq!(bob["badges"][1]["text"], "3", "the category's unread mentions");
    assert!(mark(&fake, ANN).is_none() && mark(&fake, "discord:1:2").is_none(), "only pinned DMs are marked");
    assert!(fake.toasts.iter().any(|t| t.contains("Pinned Bob in Friends")), "{:?}", fake.toasts);
    fake.keep_drawings("pin-dms");
    fake.assert_clean();
}

#[test]
fn a_second_category_sorts_after_the_first_and_a_pin_moves_between_them() {
    let mut fake = builder().start();
    pin_bob_into_a_new_category(&mut fake);
    fake.menu("pin", ANN);
    fake.click("dialog", "new", "");
    fake.set_widget("dialog", "name", "Work", "");
    fake.click("dialog", "save", "");
    assert_eq!(mark(&fake, ANN).unwrap()["order"], 1000);
    assert_eq!(mark(&fake, BOB).unwrap()["order"], 0);
    // The window of a pinned DM offers moving it, and Unpin.
    fake.menu("pin", ANN);
    let dialog = words(&fake.slots["dialog"]);
    assert!(dialog.contains("Pinned in Work") && dialog.contains("Unpin DM") && dialog.contains("Friends"), "{dialog}");
    fake.click("dialog", "pin.c1", "");
    assert_eq!(fake.storage["categories"][0]["dms"], json!([BOB, ANN]));
    assert_eq!(fake.storage["categories"][1]["dms"], json!([]));
    fake.click("dialog", "close", "");
    fake.keep_drawings("pin-dms");
    fake.assert_clean();
}

#[test]
fn the_rows_unpin_and_fold_buttons_act() {
    let mut fake = builder().stored("categories", json!([{ "id": "c1", "name": "Friends", "colour": "#ff0000", "collapsed": false, "dms": [ANN, BOB] }])).start();
    let ann = mark(&fake, ANN).expect("marked at start");
    assert_eq!(ann["buttons"][0]["id"], "fold");
    fake.clear();
    fake.click("channel.rows", "fold", ANN);
    assert_eq!(fake.storage["categories"][0]["collapsed"], true);
    assert_eq!(mark(&fake, BOB).unwrap()["hidden"], true, "the rest of a folded category is hidden");
    assert!(mark(&fake, ANN).unwrap().get("hidden").is_none(), "its first DM stands in for it");
    fake.click("channel.rows", "unpin", BOB);
    assert_eq!(fake.storage["categories"][0]["dms"], json!([ANN]));
    assert!(fake.called_with("ui.clear_rows").iter().any(|call| call["room"] == json!(BOB)), "{:?}", fake.methods());
    assert!(fake.toasts.iter().any(|t| t.contains("Unpinned Bob")));
    fake.keep_drawings("pin-dms");
    fake.assert_clean();
}

#[test]
fn the_switches_fold_the_rest_away_and_make_a_groups_category() {
    let fake = builder()
        .setting("can_collapse_dm_section", json!(true))
        .setting("dm_section_collapsed", json!(true))
        .setting("group_category", json!(true))
        .stored("categories", json!([{ "id": "c1", "name": "Friends", "colour": "#ff0000", "collapsed": false, "dms": [ANN] }]))
        .start();
    assert_eq!(mark(&fake, CY).unwrap()["hidden"], true);
    let crew = mark(&fake, CREW).unwrap();
    assert_eq!(crew["section"], "Groups");
    assert_eq!(crew["order"], 1000);
    assert!(mark(&fake, ANN).unwrap().get("hidden").is_none());
    fake.assert_clean();
}

#[test]
fn custom_order_offers_moving_and_unpin_all_asks_first() {
    let mut fake = builder()
        .setting("pin_order", json!("custom"))
        .stored("categories", json!([{ "id": "c1", "name": "Friends", "colour": "#ff0000", "collapsed": false, "dms": [ANN, BOB] }]))
        .start();
    assert_eq!(mark(&fake, ANN).unwrap()["order"], 0);
    fake.menu("pin", ANN);
    assert!(words(&fake.slots["dialog"]).contains("Move down"));
    fake.click("dialog", "down", "");
    assert_eq!(fake.storage["categories"][0]["dms"], json!([BOB, ANN]));
    assert_eq!(mark(&fake, BOB).unwrap()["order"], 0);
    fake.click("dialog", "close", "");
    // The page's own buttons move a DM and a category too, by the DM's channel number.
    fake.click("settings.page", "dup.101", "");
    assert_eq!(fake.storage["categories"][0]["dms"], json!([ANN, BOB]));
    fake.click("settings.page", "fold.c1", "");
    assert_eq!(fake.storage["categories"][0]["collapsed"], true);
    fake.click("settings.page", "fold.c1", "");
    fake.click("settings.page", "unpin_all", "");
    assert!(words(&fake.slots["dialog"]).contains("Are you sure"));
    assert!(fake.storage["categories"][0]["dms"].as_array().is_some_and(|dms| dms.len() == 2), "nothing unpinned before the answer");
    fake.click("dialog", "unpin_all_yes", "");
    assert_eq!(fake.storage["categories"], json!([]));
    fake.keep_drawings("pin-dms");
    fake.assert_clean();
}
