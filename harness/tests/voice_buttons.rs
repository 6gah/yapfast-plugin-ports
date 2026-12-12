//! Voice Buttons in the helper: the call's people are listed over the
//! account with Message, which opens the DM with that
//! person, and the People button opens the whole list.
use ports_harness::{Fake, ok, words};
use serde_json::json;

fn call() -> serde_json::Value {
    json!({ "room": "discord:1:9", "name": "Lounge", "phase": "connected", "people": [
        { "id": "10", "name": "Me", "own": true, "muted": false, "deafened": false, "speaking": false, "streaming": false, "video": false },
        { "id": "11", "name": "Ada", "own": false, "muted": true, "deafened": false, "speaking": false, "streaming": true, "video": false },
        { "id": "12", "name": "Bo", "own": false, "muted": false, "deafened": false, "speaking": false, "streaming": false, "video": false } ] })
}

#[test]
fn message_opens_the_dm_with_that_person() {
    let mut fake = Fake::new("voice-buttons")
        .setting("list", json!(true))
        .answer("voice.state", |_| ok(json!(null)))
        .answer("people.friends", |_| ok(json!([{ "id": "11", "name": "Ada", "username": "ada_l", "avatar": "" }])))
        .answer("rooms.list", |_| ok(json!([
            { "id": "discord:1:9", "name": "Lounge", "network": "discord", "server": "1", "dm": false },
            { "id": "discord:@me:50", "name": "Ada", "network": "discord", "dm": true },
            { "id": "discord:@me:51", "name": "Ada, Bo", "network": "discord", "dm": true } ])))
        .start();
    assert!(!fake.slots.contains_key("account.panel"), "nothing outside a call");
    fake.event("voice_state", Some("discord:1:9"), None, true, call());
    let panel = words(&fake.slots["account.panel"]);
    let tree = fake.slots["account.panel"].to_string();
    assert!(panel.contains("Me") && panel.contains("Ada") && tree.contains("Open DMs with Ada / @ada_l"), "{tree}");
    assert!(!panel.contains("Muted") && !panel.contains("live"), "Yapfast already marks who is muted or live: {panel}");
    assert_eq!(tree.matches("\"message\"").count(), 2, "none on your own row");
    assert!(fake.slots["voice.panel"].to_string().contains("People"));
    fake.keep_drawings("voice-buttons");

    fake.click("account.panel", "dm.1", "discord:1:9");
    assert_eq!(fake.last("discord.open_room"), json!({ "room": "discord:@me:50" }));

    fake.click("account.panel", "dm.2", "discord:1:9");
    assert_eq!(fake.called_with("discord.open_room").len(), 1, "Bo has no DM of their own");
    assert!(fake.toasts.last().unwrap().contains("DM with Bo"), "{:?}", fake.toasts);

    fake.click("voice.panel", "people", "discord:1:9");
    let dialog = words(&fake.slots["dialog"]);
    assert!(dialog.contains("In the call") && dialog.contains("3 people") && dialog.contains("Bo"), "{dialog}");
    fake.click("dialog", "dm.1", "discord:1:9");
    assert!(!fake.slots.contains_key("dialog"), "closed once the DM opened");

    fake.event("voice_state", None, None, true, json!({ "room": null, "people": [] }));
    assert!(!fake.slots.contains_key("account.panel"));
    fake.assert_clean();
}

#[test]
fn your_row_can_be_hidden_and_the_list_capped() {
    let mut fake = Fake::new("voice-buttons")
        .setting("list", json!(true))
        .setting("self", json!("hide"))
        .setting("most", json!(1))
        .setting("names", json!("username"))
        .answer("voice.state", |_| ok(call()))
        .answer("people.friends", |_| ok(json!([{ "id": "11", "name": "Ada", "username": "ada_l", "avatar": "" }])))
        .start();
    let panel = words(&fake.slots["account.panel"]);
    assert!(!panel.contains("Me") && fake.slots["account.panel"].to_string().contains("Open DMs with @ada_l") && panel.contains("1 more…"), "{panel}");
    fake.click("account.panel", "more", "discord:1:9");
    assert!(words(&fake.slots["dialog"]).contains("Bo"));
    fake.assert_clean();
}

#[test]
fn the_page_groups_the_settings_and_the_chat_button_can_go() {
    let mut fake = Fake::new("voice-buttons")
        .setting("list", json!(true))
        .setting("show_chat_button", json!(false))
        .answer("voice.state", |_| ok(call()))
        .answer("people.friends", |_| ok(json!([])))
        .start();
    let tree = fake.slots["account.panel"].to_string();
    assert!(words(&fake.slots["account.panel"]).contains("Ada") && !tree.contains("Open DMs with"), "{tree}");
    fake.input(json!({ "kind": "widget", "slot": "settings.page", "id": "#opened", "value": "", "subject": "" }));
    let page = fake.slots["settings.page"].to_string();
    for caption in ["Buttons", "Over your account", "People dialog"] {
        assert!(page.contains(caption), "{page}");
    }
    assert!(page.contains("show_chat_button") && page.contains("\"close\""), "{page}");
    fake.keep_drawings("voice-buttons-page");
    fake.change(json!({ "show_chat_button": true }));
    assert!(fake.slots["account.panel"].to_string().contains("Open DMs with"));
    fake.assert_clean();
}

#[test]
fn the_list_over_your_account_can_be_turned_off() {
    let fake = Fake::new("voice-buttons")
        .setting("list", json!(false))
        .answer("voice.state", |_| ok(call()))
        .answer("people.friends", |_| ok(json!([])))
        .start();
    assert!(!fake.slots.contains_key("account.panel"), "Yapfast's sidebar already lists the call");
    assert!(fake.slots["voice.panel"].to_string().contains("People"), "the People button stays");
    fake.assert_clean();
}
