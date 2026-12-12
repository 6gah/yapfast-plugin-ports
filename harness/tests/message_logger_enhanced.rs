//! Message Logger Enhanced in the helper: what is logged and what is left out,
//! edits, ghost pings, the log window, the lists, export and import.
use ports_harness::{Fake, ok, words};
use serde_json::{Value, json};

const ROOM: &str = "discord:1:2";

/// A message id as the host sends it: `d:<snowflake>`.
fn d(id: &str) -> String {
    if id.contains(':') { id.to_owned() } else { format!("d:{id}") }
}

fn said(id: &str, room: &str, author: &str, body: &str) -> Value {
    json!({ "id": d(id), "room": room, "body": body, "body_raw": body, "at": 1_767_225_600_000u64, "author": { "id": author, "name": format!("user{author}"), "display_name": format!("User {author}") } })
}

fn create(fake: &mut Fake, id: &str, room: &str, author: &str, body: &str) {
    fake.event("message_create", Some(room), Some(author), false, said(id, room, author, body));
}

fn edit(fake: &mut Fake, id: &str, room: &str, author: &str, body: &str) {
    let mut message = said(id, room, author, body);
    message["edited"] = json!(true);
    fake.event("message_update", Some(room), Some(author), false, message);
}

fn delete(fake: &mut Fake, id: &str, room: &str) {
    fake.event("message_delete", Some(room), None, false, json!({ "id": d(id) }));
}

/// A fake with the open conversation `ROOM` selected, so what is said in it is remembered.
fn open(mut fake: Fake) -> Fake {
    fake.event("room_selected", Some(ROOM), None, false, json!({ "id": ROOM, "name": "general", "network": "discord", "server": "1" }));
    fake
}

/// The log as stored, in its pieces: `logs.n` of them, `logs.0` on.
fn records(fake: &Fake) -> Vec<Value> {
    let count = fake.storage.get("logs.n").and_then(Value::as_u64).unwrap_or(0);
    (0..count).flat_map(|index| fake.storage.get(&format!("logs.{index}")).and_then(Value::as_array).cloned().unwrap_or_default()).collect()
}

/// A builder holding `log` as the plugin stores it.
fn with_log(builder: ports_harness::Builder, log: Value) -> ports_harness::Builder {
    builder.stored("logs.n", json!(1)).stored("logs.0", log)
}

fn status_of(fake: &Fake, id: &str) -> Option<String> {
    records(fake).iter().find(|rec| rec["id"] == id).and_then(|rec| rec["status"].as_str().map(str::to_owned))
}

/// Says `body` in `room` as `author`, deletes it, and whether it was logged.
fn logged(fake: &mut Fake, id: &str, room: &str, author: &str) -> bool {
    create(fake, id, room, author, "hello");
    delete(fake, id, room);
    status_of(fake, &format!("d:{id}")).is_some()
}

fn rooms() -> Vec<Value> {
    vec![
        json!({ "id": "discord:1:2", "name": "general", "network": "discord", "server": "1" }),
        json!({ "id": "discord:1:3", "name": "memes", "network": "discord", "server": "1" }),
        json!({ "id": "discord:5:6", "name": "dev", "network": "discord", "server": "5" }),
        json!({ "id": "discord:@me:30", "name": "Ada", "network": "discord", "dm": true }),
    ]
}

fn servers() -> Value {
    json!([{ "id": "1", "name": "The Hangout", "muted": false, "icon": "https://cdn.discordapp.com/icons/1/a.png" }, { "id": "5", "name": "Dev Den", "muted": true }, { "id": "9", "name": "Quiet", "muted": false, "muted_channels": ["33"] }])
}

fn with_rooms(builder: ports_harness::Builder) -> ports_harness::Builder {
    builder.answer("rooms.list", |_| ok(Value::Array(rooms()))).answer("servers.list", |_| ok(servers()))
}

#[test]
fn it_starts_with_no_settings_and_says_nothing() {
    let mut fake = Fake::new("message-logger-enhanced").start();
    // The look goes to Yapfast once, the default Delete Style being red text.
    assert_eq!(fake.last("messages.retain_style"), json!({ "red_text": true, "red_ground": false, "strike": false, "faded": false, "tag": false }));
    let page = fake.slots["settings.page"].to_string();
    for caption in ["Deleted and edited messages", "What is logged", "Whitelist", "Blacklist", "Saved logs", "The log window", "Logs"] {
        assert!(page.contains(caption), "{caption}: {page}");
    }
    assert!(page.contains("running both logs every message twice"), "the warning is on the page");
    assert_eq!(page.matches("\"settings_form\"").count(), 4, "four forms, one for each section's keys");
    assert!(fake.toasts.is_empty() && fake.notices.is_empty());
    assert!(fake.storage.get("logs.n").is_none(), "nothing is written until something is logged");
    // A page of nothing logged opens on Empty eh.
    fake.command("messagelog", json!({}));
    let shown = words(&fake.slots["dialog"]);
    assert!(shown.contains("Empty eh") && shown.contains("Import logs"), "{shown}");
    fake.keep_drawings("message-logger-enhanced-start");
    fake.assert_clean();
}

#[test]
fn deleted_edited_and_ghost_pinged_messages_are_kept_apart() {
    let mut fake = open(Fake::new("message-logger-enhanced").start());
    create(&mut fake, "100", ROOM, "42", "first words");
    edit(&mut fake, "100", ROOM, "42", "second words");
    edit(&mut fake, "100", ROOM, "42", "third words");
    let log = records(&fake);
    assert_eq!(log.len(), 1);
    assert_eq!(log[0]["status"], "EDITED");
    assert_eq!(log[0]["body"], "third words");
    assert_eq!(log[0]["edits"].as_array().unwrap().iter().map(|edit| edit["body"].as_str().unwrap()).collect::<Vec<_>>(), ["first words", "second words"]);
    // Deleted after edits: one record, now DELETED, its history kept.
    delete(&mut fake, "100", ROOM);
    assert_eq!(status_of(&fake, "d:100").as_deref(), Some("DELETED"));
    assert_eq!(records(&fake)[0]["edits"].as_array().unwrap().len(), 2);
    // A deleted message that mentioned you is a ghost ping, and on its own tab only.
    fake.event("message_create", Some(ROOM), Some("7"), false, json!({ "id": "d:101", "room": ROOM, "body": "@you hi", "at": 1, "mentions_me": true, "author": { "id": "7", "name": "zed" } }));
    delete(&mut fake, "101", ROOM);
    assert_eq!(status_of(&fake, "d:101").as_deref(), Some("GHOST_PINGED"));
    create(&mut fake, "102", ROOM, "8", "plain");
    edit(&mut fake, "102", ROOM, "8", "plain, edited");
    // The window's tabs.
    fake.command("messagelog", json!({}));
    assert!(words(&fake.slots["dialog"]).contains("third words"), "Deleted tab: {}", words(&fake.slots["dialog"]));
    assert!(!words(&fake.slots["dialog"]).contains("@you hi"));
    fake.set_widget("dialog", "tab", "Ghost Pinged", "");
    assert!(words(&fake.slots["dialog"]).contains("@you hi"));
    fake.set_widget("dialog", "tab", "Edited", "");
    let edited = words(&fake.slots["dialog"]);
    assert!(edited.contains("plain, edited") && edited.contains("plain ("), "the earlier version shows above the new one: {edited}");
    fake.set_widget("dialog", "tab", "Deleted", "");
    fake.assert_clean();
}

#[test]
fn an_edit_is_seen_only_for_a_message_that_was_remembered() {
    // Nothing is open and the message is from a server: not cached, so not logged.
    let mut fake = Fake::new("message-logger-enhanced").start();
    create(&mut fake, "1", ROOM, "9", "before");
    edit(&mut fake, "1", ROOM, "9", "after");
    assert!(records(&fake).is_empty());
    // Cache Messages From Servers asks for every server's.
    let mut fake = Fake::new("message-logger-enhanced").setting("cache_messages_from_servers", json!(true)).start();
    create(&mut fake, "1", ROOM, "9", "before");
    edit(&mut fake, "1", ROOM, "9", "after");
    assert_eq!(status_of(&fake, "d:1").as_deref(), Some("EDITED"));
    // A DM is always remembered.
    let mut fake = Fake::new("message-logger-enhanced").start();
    create(&mut fake, "2", "discord:@me:30", "9", "before");
    edit(&mut fake, "2", "discord:@me:30", "9", "after");
    assert_eq!(status_of(&fake, "d:2").as_deref(), Some("EDITED"));
    // An embed arriving changes no words: not an edit.
    edit(&mut fake, "2", "discord:@me:30", "9", "after");
    assert_eq!(records(&fake)[0]["edits"].as_array().unwrap().len(), 1);
}

#[test]
fn opening_a_conversation_remembers_what_yapfast_has_loaded_of_it() {
    let mut fake = Fake::new("message-logger-enhanced")
        .answer("messages.history", |_| ok(json!([said("50", ROOM, "9", "old message")])))
        .start();
    fake.event("room_selected", Some(ROOM), None, false, json!({ "id": ROOM, "name": "general" }));
    assert_eq!(fake.last("messages.history")["room"], ROOM);
    edit(&mut fake, "50", ROOM, "9", "old message, fixed");
    assert_eq!(status_of(&fake, "d:50").as_deref(), Some("EDITED"));
    assert_eq!(records(&fake)[0]["edits"][0]["body"], "old message");
}

#[test]
fn a_deletion_carries_the_message_when_yapfast_had_it_loaded() {
    let mut fake = Fake::new("message-logger-enhanced").setting("cache_messages_from_servers", json!(false)).start();
    fake.event("message_delete", Some(ROOM), None, false, json!({ "id": "d:300", "message": said("d:300", ROOM, "9", "look") }));
    assert_eq!(status_of(&fake, "d:300").as_deref(), Some("DELETED"));
    assert_eq!(records(&fake)[0]["body"], "look");
    // A deletion of something never seen, and with no message: nothing to log.
    delete(&mut fake, "999", ROOM);
    assert_eq!(records(&fake).len(), 1);
    fake.assert_clean();
}

#[test]
fn the_ignore_switches_leave_messages_out() {
    let mut fake = Fake::new("message-logger-enhanced").setting("cache_messages_from_servers", json!(true)).start();
    let bot = |fake: &mut Fake, id: &str, extra: Value| {
        let mut message = said(id, ROOM, "8", "beep");
        message["author"]["bot"] = json!(true);
        if let Some(extra) = extra.as_object() {
            for (key, value) in extra {
                message[key] = value.clone();
            }
        }
        fake.event("message_create", Some(ROOM), Some("8"), false, message);
        delete(fake, id, ROOM);
        status_of(fake, &format!("d:{id}")).is_some()
    };
    assert!(bot(&mut fake, "1", json!({})), "bots are logged by default");
    fake.change(json!({ "ignore_bots": true }));
    assert!(!bot(&mut fake, "2", json!({})), "Ignore Bots");
    fake.change(json!({ "ignore_bots": false, "ignore_webhooks": true }));
    assert!(!bot(&mut fake, "3", json!({ "webhook": true })), "Ignore Webhooks");
    assert!(bot(&mut fake, "4", json!({})), "a bot is not a webhook");
    // Ignore Self, and Ignore Self Edits alone.
    fake.event("message_create", Some(ROOM), Some("me"), true, json!({ "id": "d:5", "room": ROOM, "body": "mine", "at": 1, "edited": true, "author": { "id": "me", "name": "me", "own": true } }));
    fake.event("message_update", Some(ROOM), Some("me"), true, json!({ "id": "d:5", "room": ROOM, "body": "mine, fixed", "at": 1, "edited": true, "author": { "id": "me", "name": "me", "own": true } }));
    assert_eq!(status_of(&fake, "d:5").as_deref(), Some("EDITED"), "your own edits are logged by default");
    fake.change(json!({ "ignore_self_edits": true }));
    fake.event("message_update", Some(ROOM), Some("me"), true, json!({ "id": "d:5", "room": ROOM, "body": "mine, fixed again", "at": 1, "edited": true, "author": { "id": "me", "name": "me", "own": true } }));
    assert_eq!(records(&fake).iter().find(|rec| rec["id"] == "d:5").unwrap()["edits"].as_array().unwrap().len(), 1);
    fake.change(json!({ "ignore_self": true }));
    fake.event("message_delete", Some(ROOM), None, false, json!({ "id": "d:5", "message": { "id": "d:5", "room": ROOM, "body": "x", "at": 1, "author": { "id": "me", "name": "me", "own": true } } }));
    assert_eq!(status_of(&fake, "d:5").as_deref(), Some("EDITED"), "an ignored deletion is not logged");
    // Log Deletes and Log Edits, and Save Messages off.
    fake.change(json!({ "ignore_self": false, "log_deletes": false }));
    assert!(!logged(&mut fake, "6", ROOM, "9"));
    fake.change(json!({ "log_deletes": true, "save_messages": false }));
    assert!(!logged(&mut fake, "7", ROOM, "9"));
    fake.change(json!({ "save_messages": true }));
    assert!(logged(&mut fake, "8", ROOM, "9"));
    fake.assert_clean();
}

#[test]
fn deleted_rows_the_rules_leave_out_are_hidden_again() {
    let mut fake = Fake::new("message-logger-enhanced").setting("cache_messages_from_servers", json!(true)).setting("ignore_bots", json!(true)).start();
    let mut message = said("1", ROOM, "8", "beep");
    message["author"]["bot"] = json!(true);
    fake.event("message_create", Some(ROOM), Some("8"), false, message);
    delete(&mut fake, "1", ROOM);
    assert!(records(&fake).is_empty());
    assert_eq!(fake.decorate(ROOM, "d:1", "8", "", false)["hide"], true, "Yapfast keeps a deleted row; the plugin hides it");
    assert!(fake.decorate(ROOM, "d:2", "8", "", false).is_null());
    assert!(fake.methods().contains(&"ui.redecorate".to_owned()));
}

#[test]
fn the_whitelist_and_blacklist_decide_in_order() {
    let named = |id: &str| json!({ "id": id, "name": id });
    let mut fake = with_rooms(Fake::new("message-logger-enhanced"))
        .setting("cache_messages_from_servers", json!(true))
        .stored("black_scope", json!({ "allow": false, "servers": [named("5")], "channels": [named("discord:1:3")] }))
        .stored("white_scope", json!({ "allow": true, "servers": [], "channels": [named("discord:5:6")] }))
        .stored("black_people", json!({ "allow": false, "people": [named("40")] }))
        .stored("white_people", json!({ "allow": true, "people": [named("41")] }))
        .start();
    assert!(!logged(&mut fake, "1", "discord:1:3", "9"), "a blacklisted channel");
    assert!(logged(&mut fake, "2", "discord:1:2", "9"), "its sibling");
    assert!(logged(&mut fake, "3", "discord:5:6", "9"), "a whitelisted channel in a blacklisted server");
    assert!(!logged(&mut fake, "4", "discord:5:7", "9"), "the blacklisted server");
    assert!(!logged(&mut fake, "5", "discord:1:2", "40"), "a blacklisted user");
    assert!(logged(&mut fake, "6", "discord:1:3", "41"), "a whitelisted user in a blacklisted channel");
    assert!(!logged(&mut fake, "7", "discord:5:6", "40"), "a blacklisted user in a whitelisted channel");
    // Always Log Direct Messages comes first, as Enhanced's does.
    assert!(logged(&mut fake, "8", "discord:@me:30", "40"));
    fake.change(json!({ "always_log_dms": false }));
    assert!(!logged(&mut fake, "9", "discord:@me:30", "40"));
    fake.assert_clean();
}

#[test]
fn the_open_conversation_and_muted_places() {
    let mut fake = with_rooms(Fake::new("message-logger-enhanced"))
        .setting("cache_messages_from_servers", json!(true))
        .stored("black_scope", json!({ "allow": false, "servers": [{ "id": "1", "name": "The Hangout" }], "channels": [] }))
        .start();
    assert!(!logged(&mut fake, "1", "discord:1:2", "9"), "a blacklisted server");
    fake.event("room_selected", Some("discord:1:2"), None, false, json!({ "id": "discord:1:2", "name": "general" }));
    assert!(logged(&mut fake, "2", "discord:1:2", "9"), "Always Log Current Channel");
    fake.change(json!({ "always_log_current_channel": false }));
    assert!(!logged(&mut fake, "3", "discord:1:2", "9"));
    // Muted guilds and channels, as servers.list says.
    fake.change(json!({ "ignore_muted_guilds": true, "ignore_muted_channels": true }));
    assert!(!logged(&mut fake, "4", "discord:5:6", "9"), "a muted guild");
    assert!(!logged(&mut fake, "5", "discord:9:33", "9"), "a muted channel");
    assert!(logged(&mut fake, "6", "discord:9:34", "9"), "its sibling");
    fake.assert_clean();
}

#[test]
fn edits_show_under_the_message_as_inline_edits_says() {
    let mut fake = open(Fake::new("message-logger-enhanced").start());
    create(&mut fake, "1", ROOM, "9", "first");
    edit(&mut fake, "1", ROOM, "9", "second");
    edit(&mut fake, "1", ROOM, "9", "third");
    let shown = fake.decorate(ROOM, "d:1", "9", "third", false);
    let words_shown = words(&shown);
    assert!(words_shown.contains("first (edited)") && words_shown.contains("second (edited)"), "Inline: {shown}");
    assert!(fake.decorate(ROOM, "d:2", "9", "unrelated", false).is_null(), "a message with no history draws nothing");
    fake.change(json!({ "inline_edits": "line" }));
    assert_eq!(fake.decorate(ROOM, "d:1", "9", "third", false)["annotation"], json!({ "text": "Before the edit: second", "tone": "muted" }));
    fake.change(json!({ "inline_edits": "card" }));
    let card = fake.decorate(ROOM, "d:1", "9", "third", false);
    assert!(words(&card).contains("Earlier versions") && words(&card).contains("first (edited)"), "{card}");
    fake.change(json!({ "inline_edits": "menu" }));
    assert!(fake.decorate(ROOM, "d:1", "9", "third", false).is_null(), "Only in the menu");
    // Edits Shown keeps the newest.
    fake.change(json!({ "inline_edits": "inline", "max_edits": 1 }));
    let one = words(&fake.decorate(ROOM, "d:1", "9", "third", false));
    assert!(one.contains("second (edited)") && !one.contains("first"), "{one}");
    // The menu's history window: a tab for each version.
    fake.menu("history", "d:1");
    let history = fake.slots["dialog"].to_string();
    assert!(history.contains("Message edit history") && history.contains("Version 1") && history.contains("Current"), "{history}");
    fake.change(json!({ "max_edits": 5 }));
    fake.decorate(ROOM, "d:1", "9", "third", false);
    fake.keep_drawings("message-logger-enhanced-edits");
    fake.assert_clean();
}

#[test]
fn edit_diffs_mark_what_changed() {
    let mut fake = open(Fake::new("message-logger-enhanced").setting("show_edit_diffs", json!(true)).start());
    create(&mut fake, "1", ROOM, "9", "the cat sat");
    edit(&mut fake, "1", ROOM, "9", "the dog sat");
    let both = fake.decorate(ROOM, "d:1", "9", "the dog sat", false).to_string();
    assert!(both.contains("\"tone\":\"danger\"") && both.contains("\"tone\":\"success\"") && both.contains("~~"), "{both}");
    assert!(!both.contains("(edited)"), "a diff replaces the plain line: {both}");
    fake.change(json!({ "separated_diffs": true }));
    let separated = fake.decorate(ROOM, "d:1", "9", "the dog sat", false).to_string();
    assert!(separated.contains("danger") && !separated.contains("success"), "the earlier text, with what went marked: {separated}");
}

#[test]
fn deleted_messages_are_drawn_as_the_look_says() {
    let mut fake = Fake::new("message-logger-enhanced").start();
    fake.change(json!({ "delete_style": "overlay", "strike_deleted": true, "deleted_tag": true }));
    assert_eq!(fake.last("messages.retain_style"), json!({ "red_text": false, "red_ground": true, "strike": true, "faded": false, "tag": true }));
    fake.change(json!({ "delete_style": "text", "fade_deleted": true }));
    assert_eq!(fake.last("messages.retain_style"), json!({ "red_text": true, "red_ground": false, "strike": true, "faded": true, "tag": true }));
}

#[test]
fn collapse_deleted_hides_rows_and_a_strip_opens_them() {
    let mut fake = open(Fake::new("message-logger-enhanced").setting("collapse_deleted", json!(true)).start());
    create(&mut fake, "1", ROOM, "9", "gone");
    delete(&mut fake, "1", ROOM);
    assert_eq!(fake.decorate(ROOM, "d:1", "9", "", false)["hide"], true);
    let strip = fake.slots["banner"].to_string();
    assert!(strip.contains("1 deleted message collapsed") && strip.contains("banner.toggle") && strip.contains("Show"), "{strip}");
    fake.keep_drawings("message-logger-enhanced-banner");
    fake.click("banner", "banner.toggle", "");
    assert!(fake.decorate(ROOM, "d:1", "9", "", false).get("hide").is_none(), "the conversation's deleted rows are open");
    assert!(fake.slots["banner"].to_string().contains("shown") && fake.slots["banner"].to_string().contains("Hide"));
    fake.click("banner", "banner.toggle", "");
    assert_eq!(fake.decorate(ROOM, "d:1", "9", "", false)["hide"], true);
    fake.click("banner", "banner.logs", "");
    assert!(fake.slots["dialog"].to_string().contains("channel:discord:1:2") || words(&fake.slots["dialog"]).contains("gone"));
    // Off: no strip.
    fake.change(json!({ "collapse_deleted": false }));
    assert!(!fake.slots.contains_key("banner"));
    assert!(fake.decorate(ROOM, "d:1", "9", "", false).is_null());
    fake.assert_clean();
}

#[test]
fn the_window_filters_sorts_pages_and_acts_on_a_message() {
    let mut fake = with_rooms(Fake::new("message-logger-enhanced"))
        .setting("messages_to_display_at_once", json!(2))
        .setting("show_where_message_is_from", json!(true))
        .answer("messages.jump_to", |_| ok(json!(true)))
        .start();
    fake.event("room_selected", Some(ROOM), None, false, json!({ "id": ROOM }));
    for (n, (author, body)) in [("40", "alpha one"), ("41", "beta two"), ("40", "gamma three"), ("42", "delta four")].iter().enumerate() {
        let mut message = said(&format!("{}", 10 + n), ROOM, author, body);
        message["at"] = json!(1_767_225_600_000u64 + n as u64 * 60_000);
        fake.event("message_create", Some(ROOM), Some(author), false, message);
        delete(&mut fake, &format!("{}", 10 + n), ROOM);
    }
    fake.command("messagelog", json!({}));
    let first = words(&fake.slots["dialog"]);
    assert!(first.contains("delta four") && first.contains("gamma three") && !first.contains("beta two"), "newest first, two at a time: {first}");
    assert!(first.contains("From #general in The Hangout"), "Show Where Message Is From: {first}");
    assert!(fake.slots["dialog"].to_string().contains("Showing 1\u{2013}2 of 4"));
    fake.click("dialog", "more", "");
    let second = words(&fake.slots["dialog"]);
    assert!(second.contains("beta two") && second.contains("alpha one") && !second.contains("delta four"), "{second}");
    fake.click("dialog", "previous", "");
    assert!(words(&fake.slots["dialog"]).contains("delta four"));
    // Sort writes the setting and draws the oldest first.
    fake.click("dialog", "sort", "");
    assert_eq!(fake.last("settings.set"), json!({ "key": "sort_newest", "value": false }));
    assert!(words(&fake.slots["dialog"]).contains("alpha one") && !words(&fake.slots["dialog"]).contains("delta four"));
    // Filter Messages: words, and Enhanced's key:value.
    fake.set_widget("dialog", "filter", "user:40", "");
    let by_user = words(&fake.slots["dialog"]);
    assert!(by_user.contains("alpha one") && by_user.contains("gamma three") && !by_user.contains("beta two"), "{by_user}");
    fake.set_widget("dialog", "filter", "!user:40 has:link", "");
    assert!(words(&fake.slots["dialog"]).contains("No results in Deleted."), "{}", words(&fake.slots["dialog"]));
    fake.set_widget("dialog", "filter", "delta", "");
    assert!(words(&fake.slots["dialog"]).contains("delta four"));
    // A message's actions open when it is chosen.
    fake.click("dialog", "row.0", "");
    let open = fake.slots["dialog"].to_string();
    assert!(open.contains("act.jump.0") && open.contains("act.copy.0") && open.contains("act.delete.0") && open.contains("act.profile.0"), "{open}");
    fake.set_widget("dialog", "act.copy.0", "Message ID", "");
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "13" }));
    fake.set_widget("dialog", "act.copy.0", "Content", "");
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "delta four" }));
    fake.set_widget("dialog", "act.copy.0", "Server ID", "");
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "1" }));
    fake.click("dialog", "act.jump.0", "");
    assert_eq!(fake.last("messages.jump_to"), json!({ "room": ROOM, "message": "d:13" }));
    fake.command("messagelog", json!({ "search": "delta" }));
    fake.click("dialog", "row.0", "");
    fake.click("dialog", "act.profile.0", "");
    assert_eq!(fake.last("ui.open_profile"), json!({ "person": "42", "server": "1" }));
    fake.command("messagelog", json!({ "search": "delta" }));
    fake.click("dialog", "row.0", "");
    fake.click("dialog", "act.delete.0", "");
    assert!(status_of(&fake, "d:13").is_none() && records(&fake).len() == 3);
    fake.keep_drawings("message-logger-enhanced-window");
    fake.assert_clean();
}

#[test]
fn clear_asks_first_and_clears_what_it_says() {
    let mut fake = open(Fake::new("message-logger-enhanced").start());
    for n in 0..3 {
        create(&mut fake, &format!("{n}"), ROOM, "9", &format!("message {n}"));
        delete(&mut fake, &format!("{n}"), ROOM);
    }
    fake.command("messagelog", json!({ "search": "message 1" }));
    fake.click("dialog", "clear.visible", "");
    assert!(words(&fake.slots["dialog"]).contains("Are you sure you want to clear 1 logs"));
    fake.click("dialog", "clear.cancel", "");
    assert_eq!(records(&fake).len(), 3, "cancelled");
    assert!(words(&fake.slots["dialog"]).contains("message 1"), "back in the window");
    fake.click("dialog", "clear.visible", "");
    fake.click("dialog", "clear.confirm", "");
    assert_eq!(records(&fake).len(), 2);
    fake.click("dialog", "clear.all", "");
    assert!(words(&fake.slots["dialog"]).contains("Are you sure you want to clear all the logs"));
    fake.click("dialog", "clear.confirm", "");
    assert!(records(&fake).is_empty());
    assert!(words(&fake.slots["dialog"]).contains("Empty eh"));
    // The settings page's Clear logs.
    create(&mut fake, "9", ROOM, "9", "again");
    delete(&mut fake, "9", ROOM);
    fake.click("settings.page", "clear", "");
    assert!(words(&fake.slots["dialog"]).contains("Are you sure you want to clear all logs?"));
    fake.click("dialog", "clear.confirm", "");
    assert!(records(&fake).is_empty() && !fake.slots.contains_key("dialog"));
    assert!(fake.toasts.iter().any(|toast| toast.contains("Cleared")), "{:?}", fake.toasts);
    fake.assert_clean();
}

#[test]
fn a_channel_menus_clear_message_log_clears_that_conversation() {
    let mut fake = Fake::new("message-logger-enhanced").setting("cache_messages_from_servers", json!(true)).start();
    for (id, room) in [("1", "discord:1:2"), ("2", "discord:1:2"), ("3", "discord:1:3")] {
        create(&mut fake, id, room, "9", "x");
        delete(&mut fake, id, room);
    }
    fake.menu("c_clear", "discord:1:2");
    fake.click("dialog", "clear.confirm", "");
    assert_eq!(records(&fake).iter().map(|rec| rec["room"].as_str().unwrap()).collect::<Vec<_>>(), ["discord:1:3"]);
}

#[test]
fn clear_logs_on_restart_waits_for_yapfast_to_sign_in() {
    let mut fake = with_log(Fake::new("message-logger-enhanced").setting("clear_logs_on_restart", json!(true)), json!([{ "id": "d:1", "room": ROOM, "status": "DELETED", "author": "4", "name": "x", "body": "y", "at": 1 }]))
        .start();
    assert_eq!(records(&fake).len(), 1, "starting the plugin is not a restart");
    fake.event("account_ready", None, None, true, json!({ "account": "me" }));
    assert!(fake.storage.get("logs.n").is_none() && fake.storage.get("logs.0").is_none());
    fake.assert_clean();
}

#[test]
fn message_limit_and_time_based_cleanup() {
    let mut fake = Fake::new("message-logger-enhanced").setting("message_limit", json!(2)).setting("cache_messages_from_servers", json!(true)).start();
    for n in 0..4u64 {
        let mut message = said(&format!("{n}"), ROOM, "9", &format!("m{n}"));
        message["at"] = json!(1_767_225_600_000u64 + n * 1000);
        fake.event("message_create", Some(ROOM), Some("9"), false, message);
        delete(&mut fake, &format!("{n}"), ROOM);
    }
    let bodies: Vec<_> = records(&fake).iter().map(|rec| rec["body"].as_str().unwrap().to_owned()).collect();
    assert_eq!(bodies, ["m2", "m3"], "the oldest go");
    // Time based cleanup removes old server messages and keeps DMs and the open channel.
    let day = 86_400_000u64;
    let mut fake = Fake::new("message-logger-enhanced")
        .setting("cache_messages_from_servers", json!(true))
        .setting("time_cleanup_minutes", json!(60))
        .start();
    for (id, room, age) in [("1", "discord:1:2", 5 * day), ("3", "discord:@me:30", 5 * day), ("4", "discord:1:3", 0)] {
        let mut message = said(id, room, "9", "x");
        message["at"] = json!(1_767_225_600_000u64 - age);
        fake.event("message_create", Some(room), Some("9"), false, message);
        // The event's own time is "now"; deletion is what triggers the cleanup.
        delete(&mut fake, id, room);
    }
    let mut rooms: Vec<_> = records(&fake).iter().map(|rec| rec["id"].as_str().unwrap().to_owned()).collect();
    rooms.sort();
    assert!(rooms.contains(&"d:3".to_owned()) && rooms.contains(&"d:4".to_owned()), "a DM and a fresh message stay: {rooms:?}");
    assert!(!rooms.contains(&"d:1".to_owned()), "an old server message goes: {rooms:?}");
}

#[test]
fn pictures_of_deleted_messages_are_kept_as_asked() {
    let mut fake = Fake::new("message-logger-enhanced")
        .setting("save_images", json!(true))
        .setting("cache_messages_from_servers", json!(true))
        .answer("media.get", |payload| {
            if payload["url"] == "discord://too-big" { ok(json!({ "bytes": 5_000_000, "bytes_base64": "R0lG" })) } else { ok(json!({ "bytes": 3, "bytes_base64": "R0lG" })) }
        })
        .start();
    let files = json!([
        { "id": "a", "name": "cat.gif", "bytes": 3, "media": "discord://cat" },
        { "id": "b", "name": "notes.txt", "bytes": 10, "media": "discord://notes" },
        { "id": "c", "name": "huge.png", "bytes": 900_000_000u64, "media": "discord://too-big" },
    ]);
    let mut message = said("77", ROOM, "9", "look");
    message["attachments"] = files;
    fake.event("message_create", Some(ROOM), Some("9"), false, message);
    delete(&mut fake, "77", ROOM);
    let asked: Vec<String> = fake.called_with("media.get").iter().map(|p| p["url"].as_str().unwrap().to_owned()).collect();
    assert_eq!(asked, ["discord://cat"], "only a listed kind, under the size limit, is fetched");
    assert_eq!(fake.storage["file:d:77:0"]["bytes_base64"], "R0lG");
    let rec = &records(&fake)[0];
    assert_eq!(rec["files"][0]["kept"], "file:d:77:0");
    assert!(rec["files"][1].get("kept").is_none());
    // Save it from the window.
    fake.command("messagelog", json!({}));
    fake.click("dialog", "row.0", "");
    assert!(fake.slots["dialog"].to_string().contains("save.0.0"));
    fake.click("dialog", "save.0.0", "");
    assert_eq!(fake.last("files.save"), json!({ "name": "cat.gif", "bytes_base64": "R0lG" }));
    // Deleting the log forgets the copy.
    fake.click("dialog", "act.delete.0", "");
    assert!(fake.storage.get("file:d:77:0").is_none());
    fake.assert_clean();
}

#[test]
fn a_denied_picture_is_a_quiet_miss() {
    let mut fake = Fake::new("message-logger-enhanced")
        .setting("save_images", json!(true))
        .setting("cache_messages_from_servers", json!(true))
        .answer("media.get", |_| ports_harness::denied("no"))
        .start();
    let mut message = said("5", ROOM, "9", "look");
    message["attachments"] = json!([{ "id": "a", "name": "cat.png", "bytes": 3, "media": "discord://cat" }]);
    fake.event("message_create", Some(ROOM), Some("9"), false, message);
    delete(&mut fake, "5", ROOM);
    assert_eq!(status_of(&fake, "d:5").as_deref(), Some("DELETED"));
    assert!(fake.toasts.is_empty());
    assert!(fake.storage.get("file:d:5:0").is_none());
}

#[test]
fn ghost_pings_notify_when_asked() {
    let mut fake = open(Fake::new("message-logger-enhanced").start());
    let ping = |fake: &mut Fake, id: &str| {
        fake.event("message_create", Some(ROOM), Some("7"), false, json!({ "id": d(id), "room": ROOM, "body": "@you", "at": 1, "mentions_me": true, "author": { "id": "7", "name": "zed" } }));
        delete(fake, id, ROOM);
    };
    ping(&mut fake, "1");
    assert!(fake.called_with("notify.send").is_empty(), "no notification unless asked");
    fake.change(json!({ "notify_ghost_pings": true }));
    ping(&mut fake, "2");
    let sent = fake.last("notify.send");
    assert!(sent["text"].as_str().unwrap().starts_with("Ghost ping: zed"), "{sent}");
    assert_eq!(sent["room"], ROOM);
}

#[test]
fn menus_put_things_on_the_lists_and_move_them() {
    let mut fake = with_rooms(Fake::new("message-logger-enhanced"))
        .answer("people.get", |payload| ok(json!({ "id": payload["person"], "name": "zed" })))
        .start();
    fake.event("room_selected", Some(ROOM), None, false, json!({ "id": ROOM }));
    create(&mut fake, "50", ROOM, "40", "hi");
    // A message menu's Blacklist channel, and again to take it off.
    fake.menu("m_black_channel", "d:50");
    assert_eq!(fake.storage["black_scope"]["channels"][0]["id"], ROOM);
    assert_eq!(fake.storage["black_scope"]["channels"][0]["name"], "#general \u{b7} The Hangout");
    assert!(fake.toasts.last().unwrap().contains("Put the channel on the blacklist"), "{:?}", fake.toasts);
    assert!(!logged(&mut fake, "51", ROOM, "9"), "a blacklisted channel, though it is the open one");
    fake.menu("m_white_channel", "d:50");
    assert_eq!(fake.storage["white_scope"]["channels"][0]["id"], ROOM);
    assert_eq!(fake.storage["black_scope"]["channels"], json!([]), "a whitelist takes it off the blacklist");
    assert!(fake.toasts.last().unwrap().contains("Moved the channel from the blacklist to the whitelist"));
    fake.menu("m_white_channel", "d:50");
    assert_eq!(fake.storage["white_scope"]["channels"], json!([]));
    assert!(fake.toasts.last().unwrap().contains("Removed the channel from the whitelist"));
    // A user, from a message and from a person's own menu.
    fake.menu("m_black_user", "d:50");
    assert_eq!(fake.storage["black_people"]["people"][0]["id"], "40");
    assert_eq!(fake.storage["black_people"]["people"][0]["name"], "User 40");
    fake.menu("u_white", "40");
    assert_eq!(fake.storage["white_people"]["people"][0]["id"], "40");
    assert_eq!(fake.storage["black_people"]["people"], json!([]));
    fake.menu("u_black", "77");
    assert_eq!(fake.storage["black_people"]["people"][0]["name"], "zed", "a person nobody saw is looked up");
    // A server's menu, with or without the `discord:` in front of the id.
    fake.menu("s_black", "discord:5");
    assert_eq!(fake.storage["black_scope"]["servers"][0], json!({ "id": "5", "name": "Dev Den" }));
    fake.menu("s_white", "1");
    assert_eq!(fake.storage["white_scope"]["servers"][0]["name"], "The Hangout");
    assert_eq!(fake.storage["white_scope"]["servers"][0]["icon"], "https://cdn.discordapp.com/icons/1/a.png");
    // A group DM or channel from its own menu.
    fake.menu("c_black", "discord:@me:30");
    assert_eq!(fake.storage["black_scope"]["channels"][0]["name"], "Ada");
    // Open logs for ... opens the window on a filter.
    fake.menu("c_open", "discord:5:6");
    assert!(fake.slots["dialog"].to_string().contains("channel:discord:5:6"));
    fake.menu("u_open", "40");
    assert!(fake.slots["dialog"].to_string().contains("user:40"));
    fake.menu("s_open", "discord:5");
    assert!(fake.slots["dialog"].to_string().contains("server:5"));
    fake.keep_drawings("message-logger-enhanced-lists");
    fake.assert_clean();
}

#[test]
fn the_page_edits_the_lists() {
    let mut fake = with_rooms(Fake::new("message-logger-enhanced")).start();
    fake.click("settings.page", "#opened", "");
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("white_scope.add.servers") && page.contains("black_scope.add.channels") && page.contains("The Hangout"), "{page}");
    fake.set_widget("settings.page", "black_scope.pick.servers", "Dev Den", "");
    fake.click("settings.page", "black_scope.add.servers", "");
    assert_eq!(fake.storage["black_scope"]["servers"][0]["id"], "5");
    fake.click("settings.page", "black_scope.remove.servers.0", "");
    assert_eq!(fake.storage["black_scope"]["servers"], json!([]));
    fake.assert_clean();
}

#[test]
fn removing_a_message_from_the_log() {
    let mut fake = open(Fake::new("message-logger-enhanced").start());
    create(&mut fake, "1", ROOM, "9", "one");
    delete(&mut fake, "1", ROOM);
    create(&mut fake, "2", ROOM, "9", "two");
    edit(&mut fake, "2", ROOM, "9", "two, edited");
    fake.menu("m_remove_temp", "d:2");
    assert!(fake.decorate(ROOM, "d:2", "9", "two, edited", false).is_null(), "its edit lines are gone for now");
    assert_eq!(records(&fake).len(), 2, "but still logged");
    fake.menu("m_remove_temp", "d:1");
    assert_eq!(fake.decorate(ROOM, "d:1", "9", "", false)["hide"], true, "a deleted row is hidden");
    assert_eq!(records(&fake).len(), 2);
    fake.menu("m_remove_perm", "d:1");
    assert_eq!(records(&fake).len(), 1);
    fake.menu("m_remove_perm", "d:404");
    assert!(fake.toasts.last().unwrap().contains("Nothing was logged"));
    fake.change(json!({ "permanently_remove_log_by_default": true }));
    fake.menu("m_remove_temp", "d:2");
    assert!(records(&fake).is_empty(), "Permanently Remove Log By Default");
    fake.assert_clean();
}

#[test]
fn hiding_a_message_from_other_loggers_edits_then_deletes_it() {
    let mut fake = open(Fake::new("message-logger-enhanced").setting("hide_message_from_message_loggers", json!(true)).setting("hide_message_replacement", json!("nothing to see")).start());
    fake.event("message_create", Some(ROOM), Some("me"), true, json!({ "id": "d:9", "room": ROOM, "body": "secret", "at": 1, "edited": true, "author": { "id": "me", "name": "me", "own": true } }));
    fake.menu("m_hide", "d:9");
    let calls = fake.methods();
    let edit_at = calls.iter().position(|method| method == "messages.edit").expect("an edit");
    let delete_at = calls.iter().position(|method| method == "messages.delete").expect("a delete");
    assert!(edit_at < delete_at);
    assert_eq!(fake.last("messages.edit"), json!({ "room": ROOM, "message": "d:9", "body": "nothing to see" }));
    assert_eq!(fake.last("messages.delete"), json!({ "room": ROOM, "message": "d:9" }));
    // The edit and the deletion that come back are not logged.
    fake.event("message_update", Some(ROOM), Some("me"), true, json!({ "id": "d:9", "room": ROOM, "body": "nothing to see", "at": 1, "edited": true, "author": { "id": "me", "name": "me", "own": true } }));
    fake.event("message_delete", Some(ROOM), None, true, json!({ "id": "d:9" }));
    assert!(records(&fake).is_empty());
    assert_eq!(fake.decorate(ROOM, "d:9", "me", "", true)["hide"], true, "its kept row is hidden too");
    // The row is in the message menu only when asked and for your own messages.
    let rows = fake.manifest["menus"].as_array().unwrap();
    let hide = rows.iter().find(|row| row["action"] == "m_hide").unwrap();
    assert_eq!(hide["when"]["own"], true);
    assert_eq!(hide["when"]["setting"]["setting"], "hide_message_from_message_loggers");
    fake.assert_clean();
}

#[test]
fn a_refused_edit_leaves_the_message_alone() {
    let mut fake = open(Fake::new("message-logger-enhanced").setting("hide_message_from_message_loggers", json!(true)).answer("messages.edit", |_| ports_harness::denied("no gesture")).start());
    fake.event("message_create", Some(ROOM), Some("me"), true, json!({ "id": "d:9", "room": ROOM, "body": "secret", "at": 1, "edited": true, "author": { "id": "me", "name": "me", "own": true } }));
    fake.menu("m_hide", "d:9");
    assert!(fake.called_with("messages.delete").is_empty());
    assert!(fake.toasts.last().unwrap().contains("left alone"), "{:?}", fake.toasts);
}

fn stored_log() -> Value {
    json!([
        { "id": "d:900", "room": "discord:1:2", "status": "GHOST_PINGED", "author": "42", "name": "Ada", "username": "ada_l", "avatar": "https://cdn.discordapp.com/avatars/42/abc123.png",
          "body": "hey @you", "at": 1_767_225_600_000u64, "edits": [{ "at": 1_767_225_660_000u64, "body": "hey" }], "deleted_at": 1_767_225_720_000u64, "mentions_me": true,
          "files": [{ "name": "cat.png", "bytes": 5, "content_type": "image/png" }] },
        { "id": "d:901", "room": "discord:@me:30", "status": "DELETED", "author": "7", "name": "Zed", "body": "see you", "at": 1_767_225_700_000u64 },
    ])
}

#[test]
fn export_writes_equicords_file() {
    let mut fake = with_log(Fake::new("message-logger-enhanced"), stored_log()).start();
    fake.click("settings.page", "export", "");
    let saved = fake.last("files.save");
    assert_eq!(saved["name"], "message-logger-logs-idb.json");
    let file: Value = serde_json::from_str(saved["text"].as_str().unwrap()).expect("the file is JSON");
    let first = &file["messages"][0];
    assert_eq!((first["message_id"].as_str(), first["channel_id"].as_str(), first["status"].as_str()), (Some("900"), Some("2"), Some("GHOST_PINGED")));
    assert_eq!(first["message"]["guildId"], "1");
    assert_eq!(first["message"]["author"]["avatar"], "abc123");
    assert_eq!(first["message"]["editHistory"][0]["content"], "hey");
    assert!(file["messages"][1]["message"].get("guildId").is_none(), "a DM has no server");
    fake.finish("files.save", ok(json!({ "saved": true, "name": "message-logger-logs-idb.json" })));
    assert!(fake.toasts.iter().any(|toast| toast == "Successfully exported 2 logs"), "{:?}", fake.toasts);
    fake.change(json!({ "export_format": "text" }));
    fake.click("settings.page", "export", "");
    let text = fake.last("files.save");
    assert_eq!(text["name"], "message-logger-logs-idb.txt");
    assert!(text["text"].as_str().unwrap().contains("Ada in discord:1:2 ghost pinged and deleted"));
    fake.assert_clean();
}

/// A batch of events: each message written, then deleted.
fn bulk(fake: &mut Fake, count: u64, body: &str) {
    let mut events = Vec::new();
    for n in 0..count {
        let message = json!({ "id": format!("d:{n}"), "room": ROOM, "body": body, "at": 1_767_225_600_000u64 + n, "author": { "id": "4", "name": "x" } });
        events.push(json!({ "kind": "message_create", "network": "discord", "at": fake.clock_ms, "room": ROOM, "author": "4", "own": false, "payload": message }));
        events.push(json!({ "kind": "message_delete", "network": "discord", "at": fake.clock_ms, "room": ROOM, "own": false, "payload": { "id": format!("d:{n}") } }));
    }
    fake.events(events);
}

#[test]
fn a_log_too_big_for_one_save_goes_in_parts() {
    let mut fake = Fake::new("message-logger-enhanced").setting("message_limit", json!(5000)).setting("cache_messages_from_servers", json!(true)).setting("cache_limit", json!(5000)).start();
    bulk(&mut fake, 300, &"x".repeat(3000));
    // A light log is written at once; a burst past that waits for its timer, one write for all.
    let before = fake.called_with("storage.set").len();
    assert!(before < 100, "{before} writes for 300 deletions");
    assert!(records(&fake).len() < 300, "the rest waits for its timer");
    fake.tick("save");
    let count = fake.storage["logs.n"].as_u64().unwrap();
    assert!(count >= 3, "the log is stored in pieces, one value being one answer: {count}");
    for index in 0..count {
        assert!(fake.storage[&format!("logs.{index}")].to_string().len() < 400_000, "piece {index}");
    }
    assert_eq!(records(&fake).len(), 300);
    fake.click("settings.page", "export", "");
    assert!(fake.called_with("files.save").is_empty(), "the person picks each part");
    let dialog = fake.slots["dialog"].to_string();
    assert!(dialog.contains("export.part.0") && dialog.contains("export.part.1") && dialog.contains("Part 1 of"), "{dialog}");
    fake.click("dialog", "export.part.1", "");
    let saved = fake.last("files.save");
    assert!(saved["name"].as_str().unwrap().starts_with("message-logger-logs-idb-2"), "{saved}");
    assert!(saved["text"].as_str().unwrap().len() <= 768 * 1024);
    fake.assert_clean();
}

#[test]
fn a_restart_reads_the_log_back_from_its_pieces() {
    let mut first = Fake::new("message-logger-enhanced").setting("message_limit", json!(5000)).setting("cache_messages_from_servers", json!(true)).setting("cache_limit", json!(5000)).start();
    bulk(&mut first, 120, &"y".repeat(3000));
    first.tick("save");
    let pieces = first.storage["logs.n"].as_u64().unwrap();
    assert!(pieces >= 2);
    let mut again = Fake::new("message-logger-enhanced");
    for (key, value) in &first.storage {
        again = again.stored(key, value.clone());
    }
    let mut again = again.start();
    again.command("messagelog", json!({}));
    assert!(again.slots["dialog"].to_string().contains("Showing 1"), "the log came back");
    assert_eq!(records(&again).len(), 120);
}

#[test]
fn a_piece_that_cannot_be_read_is_never_written_over() {
    let mut fake = Fake::new("message-logger-enhanced")
        .stored("logs.n", json!(2))
        .stored("logs.0", json!([{ "id": "d:1", "room": ROOM, "status": "DELETED", "author": "4", "name": "x", "body": "y", "at": 1 }]))
        .answer("storage.get", |payload| if payload["key"] == "logs.1" { ports_harness::pending("later") } else { ok(json!(null)) })
        .start();
    create(&mut fake, "2", "discord:@me:3", "9", "x");
    delete(&mut fake, "2", "discord:@me:3");
    assert!(fake.storage.get("logs.1").is_none() && fake.storage["logs.n"] == json!(2), "the stored log is left as it was");
    assert!(fake.called_with("storage.set").iter().all(|set| !set["key"].as_str().unwrap().starts_with("logs")), "nothing of it was written");
}

fn chunked(file: Value) -> ports_harness::Builder {
    let bytes = ports_harness::base64(file.to_string().as_bytes());
    Fake::new("message-logger-enhanced").answer("http.read", move |_| ok(json!({ "data_base64": bytes.clone(), "eof": true })))
}

#[test]
fn import_reads_equicords_file_and_adds_what_is_missing() {
    let theirs = json!({ "messages": [
        { "message_id": "5", "channel_id": "6", "status": "DELETED", "message": { "id": "5", "channel_id": "6", "guild_id": "7", "content": "from equicord", "timestamp": "2025-05-05T05:05:05.000Z",
          "author": { "id": "9", "username": "zed", "globalName": "Zed", "avatar": "ff00" }, "attachments": [], "deleted": true, "deletedTimestamp": "2025-05-05T06:00:00.000Z" } },
        { "message_id": "d:900", "channel_id": "2", "status": "DELETED", "message": { "id": "900", "channel_id": "2", "guildId": "1", "content": "already here", "timestamp": "2026-01-01T00:00:00.000Z", "author": { "id": "42", "username": "ada" } } },
        { "nonsense": true },
        { "message_id": "8", "channel_id": "6", "status": "EDITED", "message": { "id": "8", "channel_id": "6", "content": "x", "timestamp": "2025-05-05" } },
    ] });
    let mut fake = with_log(chunked(theirs), stored_log()).start();
    fake.click("settings.page", "import", "");
    assert_eq!(fake.last("files.open")["extensions"], json!(["json"]));
    fake.finish("files.open", ok(json!({ "opened": true, "body": 3, "name": "x.json", "bytes": 800 })));
    assert_eq!(fake.last("http.release"), json!({ "body": 3 }));
    let log = records(&fake);
    assert_eq!(log.len(), 3, "one new record: {log:?}");
    let new = log.iter().find(|rec| rec["id"] == "d:5").unwrap();
    assert_eq!((new["room"].as_str(), new["name"].as_str(), new["body"].as_str()), (Some("discord:7:6"), Some("Zed"), Some("from equicord")));
    assert_eq!(new["avatar"], "https://cdn.discordapp.com/avatars/9/ff00.png");
    assert_eq!(log[0]["id"], "d:5", "kept by date, oldest first");
    assert!(fake.toasts.iter().any(|toast| toast == "Successfully imported 1 logs"), "{:?}", fake.toasts);
    fake.assert_clean();
}

#[test]
fn import_says_when_it_found_nothing_and_when_it_cannot_read() {
    let mut fake = chunked(json!({ "other": 1 })).start();
    fake.click("settings.page", "import", "");
    fake.finish("files.open", ok(json!({ "opened": true, "body": 3, "bytes": 8 })));
    assert!(fake.toasts.iter().any(|toast| toast == "No messages found in log file"), "{:?}", fake.toasts);
    // A cancel is quiet, a refusal is said, and a file too big is refused before it is read.
    fake.click("settings.page", "import", "");
    fake.finish("files.open", ok(json!({ "opened": false })));
    let said = fake.toasts.len();
    fake.click("settings.page", "import", "");
    fake.finish("files.open", ports_harness::denied("not now"));
    assert_eq!(fake.toasts.len(), said + 1);
    assert!(fake.toasts.last().unwrap().contains("Couldn't import the logs: not now"));
    fake.click("settings.page", "import", "");
    fake.finish("files.open", ok(json!({ "opened": true, "body": 4, "bytes": 60_000_000u64 })));
    assert!(fake.toasts.last().unwrap().contains("more than 24 MB"));
    assert_eq!(fake.last("http.release"), json!({ "body": 4 }));
    fake.assert_clean();
}

#[test]
fn a_log_the_window_shows_empty_offers_import() {
    let mut fake = chunked(json!({ "messages": [] })).start();
    fake.command("messagelog", json!({}));
    fake.click("dialog", "import", "");
    assert_eq!(fake.last("files.open")["title"], "Import logs");
}

#[test]
fn the_page_has_every_setting_and_its_buttons() {
    let fake = Fake::new("message-logger-enhanced").start();
    let page = fake.slots["settings.page"].to_string();
    let drawn: Vec<&str> = fake.slots["settings.page"]["rows"].as_array().unwrap().iter().flat_map(|row| row["cells"].as_array().into_iter().flatten()).filter(|cell| cell["kind"] == "settings_form").flat_map(|cell| cell["options"].as_array().unwrap().iter().map(|key| key.as_str().unwrap())).collect();
    let declared: Vec<&str> = fake.manifest["settings"].as_array().unwrap().iter().map(|setting| setting["key"].as_str().unwrap()).collect();
    for key in &declared {
        assert_eq!(drawn.iter().filter(|drawn| *drawn == key).count(), 1, "{key} is drawn once");
    }
    assert_eq!(drawn.len(), declared.len());
    for button in ["\"export\"", "\"import\"", "\"clear\"", "\"open\""] {
        assert!(page.contains(button), "{button}");
    }
    fake.keep_drawings("message-logger-enhanced-page");
}

#[test]
fn the_page_walk_for_the_pictures() {
    let mut fake = with_rooms(with_log(Fake::new("message-logger-enhanced"), stored_log()))
        .answer("people.friends", |_| ok(json!([{ "id": "40", "name": "juno" }, { "id": "41", "name": "marcus" }])))
        .start();
    fake.click("settings.page", "#opened", "");
    let mut steps = vec![json!({ "step": "opened", "page": fake.slots["settings.page"] })];
    for (id, value) in [("white_scope.pick.servers", "Dev Den"), ("white_scope.add.servers", ""), ("black_scope.pick.channels", "#memes \u{b7} The Hangout"), ("black_scope.add.channels", ""), ("black_people.pick", "marcus"), ("black_people.add", "")] {
        fake.set_widget("settings.page", id, value, "");
        steps.push(json!({ "step": id, "page": fake.slots["settings.page"] }));
    }
    std::fs::write(ports_harness::root().join("harness/out/message-logger-enhanced-walk.json"), serde_json::to_vec_pretty(&json!(steps)).unwrap()).unwrap();
    assert_eq!(fake.storage["white_scope"]["servers"][0]["id"], "5");
    assert_eq!(fake.storage["black_scope"]["channels"][0]["id"], "discord:1:3");
    assert_eq!(fake.storage["black_people"]["people"][0]["id"], "41");
}

#[test]
fn a_very_long_list_still_fits_the_page() {
    let people: Vec<Value> = (0..150).map(|n| json!({ "id": format!("{n}"), "name": format!("person {n}") })).collect();
    let fake = Fake::new("message-logger-enhanced").stored("black_people", json!({ "allow": false, "people": people })).start();
    assert!(fake.slots.contains_key("settings.page"), "the page drew");
    assert!(fake.refusals.is_empty());
    assert!(fake.slots["settings.page"].to_string().contains("More entries are not listed"));
}

#[test]
fn the_window_stays_inside_the_dialogs_cap() {
    let log: Vec<Value> = (0..300)
        .map(|n| json!({ "id": format!("d:{n}"), "room": ROOM, "status": "DELETED", "author": "4", "name": "x", "body": "a message", "at": 1_000 + n,
            "files": [{ "name": "a.png", "bytes": 1 }], "edits": [{ "at": 1, "body": "before" }] }))
        .collect();
    let mut fake = with_log(Fake::new("message-logger-enhanced").setting("messages_to_display_at_once", json!(1000)), json!(log)).start();
    fake.command("messagelog", json!({}));
    assert!(fake.refusals.is_empty(), "{:?}", fake.refusals);
    assert!(fake.slots["dialog"].to_string().contains("Load more"));
    fake.click("dialog", "more", "");
    assert!(fake.slots["dialog"].to_string().contains("Previous"));
    assert!(fake.refusals.is_empty());
}

#[test]
fn a_preview_arriving_is_not_an_edit() {
    let mut fake = open(Fake::new("message-logger-enhanced").start());
    let link = "https://klipy.com/gifs/dance";
    create(&mut fake, "7", ROOM, "9", link);
    // The updates Discord sends when the link's preview arrives carry no
    // edited_timestamp, whatever words the host draws for the message.
    fake.event("message_update", Some(ROOM), Some("9"), false, said("7", ROOM, "9", ""));
    fake.event("message_update", Some(ROOM), Some("9"), false, said("7", ROOM, "9", link));
    assert!(fake.decorate(ROOM, "d:7", "9", link, false).is_null(), "no (edited) line");
    assert!(fake.storage.get("log").and_then(|log| log.as_array().cloned()).unwrap_or_default().is_empty(), "nothing logged");
    edit(&mut fake, "7", ROOM, "9", "dance, edited");
    let shown = words(&fake.decorate(ROOM, "d:7", "9", "dance, edited", false));
    assert!(shown.contains(link), "the real edit keeps the earlier words, the link: {shown}");
}
