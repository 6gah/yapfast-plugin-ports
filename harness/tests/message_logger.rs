//! Message Logger in the helper: deletions and edits are logged with what
//! was said, an edited row shows its earlier text, and the log exports.
use ports_harness::{Fake, ok, words};
use serde_json::json;

fn message(id: &str, body: &str) -> serde_json::Value {
    json!({ "id": id, "room": "discord:1:2", "body": body, "at": 1,
            "author": { "id": "42", "name": "ada", "display_name": "Ada" } })
}

#[test]
fn deletes_and_edits_are_kept() {
    let mut fake = Fake::new("message-logger")
        .stored("config", json!({ "where_from": true }))
        .answer("rooms.list", |_| ok(json!([{ "id": "discord:1:2", "name": "general", "network": "discord", "server": "1" }])))
        .answer("servers.list", |_| ok(json!([{ "id": "1", "name": "the hangout", "muted": false }])))
        .start();
    fake.event("message_create", Some("discord:1:2"), Some("42"), false, message("100", "first words"));
    let mut second = message("100", "second words");
    second["edited"] = json!(true);
    fake.event("message_update", Some("discord:1:2"), Some("42"), false, second);
    let decoration = fake.decorate("discord:1:2", "100", "42", "second words", false);
    assert_eq!(decoration["annotation"], json!({ "text": "first words (edited)", "tone": "muted" }), "Vencord's Inline Edits is on by default");
    fake.event("message_create", Some("discord:1:2"), Some("42"), false, message("101", "secret"));
    fake.event("message_delete", Some("discord:1:2"), None, false, json!({ "id": "101" }));
    let log = fake.storage["log"].as_array().unwrap().clone();
    assert_eq!(log.len(), 2);
    assert_eq!(log[1]["kind"], "deleted");
    assert_eq!(log[1]["said"]["body"], "secret");
    fake.command("logger", json!({}));
    let shown = words(&fake.slots["dialog"]);
    assert!(shown.contains("secret") && shown.contains("Now: second words"), "{shown}");
    assert!(shown.contains("Deleted in #general (the hangout)") && shown.contains("Edited in #general"), "Show Where Message Is From: {shown}");
    fake.keep_drawings("message-logger");
    fake.click("settings.page", "export", "");
    let saved = fake.last("files.save");
    assert_eq!(saved["name"], "message-log.txt");
    assert!(saved["text"].as_str().unwrap().contains("Ada in discord:1:2 deleted: \"secret\""));
    fake.menu("history", "100");
    assert!(words(&fake.slots["dialog"]).contains("first words"));
    fake.assert_clean();
}

#[test]
fn a_deletion_carries_the_message_and_its_files() {
    let mut fake = Fake::new("message-logger").start();
    fake.event("message_delete", Some("discord:1:2"), None, false, json!({ "id": "d:300", "message": {
        "id": "d:300", "room": "discord:1:2", "body": "look", "at": 1, "author": { "id": "9", "name": "zed" },
        "attachments": [{ "id": "a", "name": "cat.png", "bytes": 10, "media": "discord://a" }] } }));
    let log = fake.storage["log"].as_array().unwrap();
    assert_eq!(log[0]["said"]["files"], json!(["cat.png"]));
}

fn said(id: &str, room: &str, author: &str, body: &str) -> serde_json::Value {
    json!({ "id": id, "room": room, "body": body, "at": 1, "author": { "id": author, "name": format!("user{author}") } })
}

/// Deletes `id` (seen in `room`, by `author`) and says whether it was logged.
fn logged(fake: &mut Fake, id: &str, room: &str, author: &str) -> bool {
    fake.event("message_create", Some(room), Some(author), false, said(id, room, author, "hello"));
    fake.event("message_delete", Some(room), None, false, json!({ "id": id }));
    fake.storage.get("log").and_then(|log| log.as_array().cloned()).unwrap_or_default().iter().any(|entry| entry["message"] == id)
}

fn named(id: &str) -> serde_json::Value {
    json!({ "id": id, "name": id })
}

#[test]
fn the_blocklist_leaves_out_each_kind() {
    let mut fake = Fake::new("message-logger")
        .stored("config", json!({ "scope": { "allow": false, "servers": [named("10")], "channels": [named("discord:20:21")],
            "dms": [named("discord:@me:30")], "people": [named("40")] } }))
        .start();
    assert!(!logged(&mut fake, "d:1", "discord:10:11", "5"), "a blocked server");
    assert!(!logged(&mut fake, "d:2", "discord:20:21", "5"), "a blocked channel");
    assert!(logged(&mut fake, "d:3", "discord:20:22", "5"), "the server's other channel");
    assert!(!logged(&mut fake, "d:4", "discord:@me:30", "5"), "a blocked DM");
    assert!(logged(&mut fake, "d:5", "discord:@me:31", "5"));
    assert!(!logged(&mut fake, "d:6", "discord:50:51", "40"), "a blocked person");
    fake.assert_clean();
}

#[test]
fn the_allowlist_logs_only_each_kind() {
    let mut fake = Fake::new("message-logger")
        .stored("config", json!({ "scope": { "allow": true, "always_dms": false, "servers": [named("10")], "channels": [named("discord:20:21")],
            "dms": [named("discord:@me:30")], "people": [named("40")] } }))
        .start();
    assert!(logged(&mut fake, "d:1", "discord:10:11", "5"), "an allowed server");
    assert!(logged(&mut fake, "d:2", "discord:20:21", "5"), "an allowed channel");
    assert!(!logged(&mut fake, "d:3", "discord:20:22", "5"));
    assert!(logged(&mut fake, "d:4", "discord:@me:30", "5"), "an allowed DM");
    assert!(!logged(&mut fake, "d:5", "discord:@me:31", "5"));
    assert!(logged(&mut fake, "d:6", "discord:50:51", "40"), "an allowed person");
    assert!(!logged(&mut fake, "d:7", "discord:50:51", "41"));
}

#[test]
fn menus_and_the_pickers_edit_the_lists() {
    let mut fake = Fake::new("message-logger")
        .answer("rooms.list", |_| ok(json!([
            { "id": "discord:10:11", "name": "general", "network": "discord", "server": "10" },
            { "id": "discord:@me:30", "name": "Ada", "network": "discord", "dm": true }
        ])))
        .answer("rooms.get", |payload| ok(json!({ "id": payload["room"], "name": "memes", "network": "discord", "server": "10" })))
        .start();
    fake.menu("skip-channel", "discord:10:12");
    let config = &fake.storage["config"]["scope"];
    assert_eq!(config["channels"], json!([{ "id": "discord:10:12", "name": "#memes" }]));
    assert!(!logged(&mut fake, "d:1", "discord:10:12", "5"));
    // The page's picker adds a server by name, and Remove takes it away.
    let page = words(&fake.slots["settings.page"]);
    assert!(page.contains("#general") && page.contains("Delete Style") && page.contains("Log Deletes"), "{page}");
    fake.keep_drawings("message-logger-page");
    fake.click("settings.page", "add.servers", "");
    assert_eq!(fake.storage["config"]["scope"]["servers"][0]["id"], "10");
    assert!(!logged(&mut fake, "d:2", "discord:10:11", "5"));
    fake.click("settings.page", "remove.servers.0", "");
    assert!(logged(&mut fake, "d:3", "discord:10:11", "5"));
    // Switching to the allowlist makes "Log this" add.
    fake.set_widget("settings.page", "mode", "Only what's listed", "");
    fake.menu("log-person", "77");
    assert_eq!(fake.storage["config"]["scope"]["people"][0]["id"], "77");
    assert!(logged(&mut fake, "d:4", "discord:99:98", "77"));
    // The one "Log or stop logging this" row flips it back and forth.
    fake.menu("toggle-person", "77");
    assert_eq!(fake.storage["config"]["scope"]["people"], json!([]));
    assert!(!logged(&mut fake, "d:5", "discord:99:98", "77"));
    fake.menu("toggle-person", "77");
    assert!(logged(&mut fake, "d:6", "discord:99:98", "77"));
    fake.set_widget("settings.page", "mode", "Everything except what's listed", "");
    assert!(!logged(&mut fake, "d:7", "discord:10:12", "5"), "left out earlier");
    fake.menu("toggle-channel", "discord:10:12");
    assert!(logged(&mut fake, "d:8", "discord:10:12", "5"));
}

#[test]
fn files_ghost_pings_looks_and_collapsing() {
    let mut fake = Fake::new("message-logger")
        .answer("media.get", |_| ok(json!({ "bytes": 3, "bytes_base64": "R0lG" })))
        .start();
    // The look is sent at start, and again each time one part changes;
    // each call carries the whole look.
    let first = fake.last("messages.retain_style");
    // Vencord's default Delete Style, Red text: the red words only.
    assert_eq!(first, json!({ "red_text": true, "red_ground": false, "strike": false, "faded": false, "tag": false }));
    fake.set_widget("settings.page", "strike", "true", "");
    fake.set_widget("settings.page", "tag", "true", "");
    assert_eq!(fake.last("messages.retain_style"), json!({ "red_text": true, "red_ground": false, "strike": true, "faded": false, "tag": true }));
    assert_eq!(fake.called_with("messages.retain_style").len(), 3);
    assert_eq!(fake.storage["config"]["look"]["strike"], true);
    fake.event("message_delete", Some("discord:1:2"), None, false, json!({ "id": "d:9", "message": {
        "id": "d:9", "room": "discord:1:2", "body": "hey <@me>", "at": 1, "mentions_me": true, "author": { "id": "5", "name": "zed" },
        "attachments": [{ "id": "a", "name": "cat.gif", "bytes": 3, "media": "discord://a" }] } }));
    assert!(fake.last("notify.send")["text"].as_str().unwrap().starts_with("Ghost ping: zed"));
    let entry = &fake.storage["log"][0];
    assert_eq!(entry["kept"][0], "file:d:9:0");
    assert_eq!(fake.storage["file:d:9:0"]["bytes_base64"], "R0lG");
    fake.set_widget("settings.page", "collapse", "true", "");
    let collapsed = fake.decorate("discord:1:2", "d:9", "5", "", false);
    assert_eq!(collapsed["hide"], true);
    fake.click("message", "show-deleted", "d:9");
    assert!(fake.decorate("discord:1:2", "d:9", "5", "", false).get("hide").is_none());
    fake.command("logger", json!({}));
    fake.click("dialog", "save.0.0", "discord:1:2");
    assert_eq!(fake.last("files.save"), json!({ "name": "cat.gif", "bytes_base64": "R0lG" }));
}

/// The settings page used step by step, for the screenshots and the video.
#[test]
fn a_recorded_walk_through_the_settings_page() {
    let mut fake = Fake::new("message-logger")
        .answer("rooms.list", |_| ok(json!([
            { "id": "discord:10:11", "name": "general", "network": "discord", "server": "10" },
            { "id": "discord:10:12", "name": "memes", "network": "discord", "server": "10" },
            { "id": "discord:20:21", "name": "dev", "network": "discord", "server": "20" },
            { "id": "discord:@me:30", "name": "Ada", "network": "discord", "dm": true },
            { "id": "discord:@me:31", "name": "trip crew", "network": "discord", "dm": true }
        ])))
        .answer("rooms.get", |payload| ok(json!({ "id": payload["room"], "name": "memes", "network": "discord", "server": "10" })))
        .start();
    for (id, name) in [("41", "Juno"), ("42", "Marcus"), ("43", "Priya")] {
        fake.event("message_create", Some("discord:10:11"), Some(id), false,
            json!({ "id": format!("d:{id}"), "room": "discord:10:11", "body": "hi", "at": 1, "author": { "id": id, "name": name } }));
    }
    let steps: Vec<(&str, &str, &str)> = vec![
        ("", "", ""),
        ("pick.servers", "Server · #dev", "scroll"),
        ("add.servers", "", ""),
        ("pick.channels", "#memes", ""),
        ("add.channels", "", ""),
        ("pick.people", "Marcus", ""),
        ("add.people", "", ""),
        ("mode.allow", "", ""),
        ("strike", "true", "scroll"),
        ("collapse", "true", ""),
        ("show_edits.2", "", ""),
        ("file_kb", "640", "scroll"),
    ];
    let mut out = Vec::new();
    for (id, value, how) in steps {
        if !id.is_empty() {
            fake.set_widget("settings.page", id, value, "");
        }
        out.push(json!({ "step": id, "value": value, "how": how, "page": fake.slots["settings.page"] }));
    }
    std::fs::write(ports_harness::root().join("harness/out/message-logger-walk.json"), serde_json::to_vec_pretty(&json!(out)).unwrap()).unwrap();
    let scope = &fake.storage["config"]["scope"];
    assert_eq!(scope["servers"][0]["id"], "20");
    assert_eq!(scope["channels"][0]["id"], "discord:10:12");
    assert_eq!(scope["people"][0]["id"], "42");
    assert_eq!(scope["allow"], true);
}

#[test]
fn the_added_rows_leave_out_and_keep_as_they_say() {
    let mut fake = Fake::new("message-logger")
        .stored("config", json!({ "days": 2, "own_edits": true }))
        .answer("servers.list", |_| ok(json!([
            { "id": "10", "name": "Loud", "muted": true },
            { "id": "20", "name": "Calm", "muted": false, "muted_channels": ["22"] }
        ])))
        .answer("people.blocked", |_| ok(json!([{ "id": "66", "name": "troll" }])))
        .start();
    assert_eq!(fake.storage["config"]["minutes"], 2880, "Days Kept moved into minutes once");
    assert!(fake.storage["config"].get("days").is_none());
    assert!(!logged(&mut fake, "1", "discord:5:6", "66"), "Ignore Blocked Users is on by default");
    assert!(logged(&mut fake, "2", "discord:10:11", "7"), "muted guilds count only when asked");
    fake.set_widget("settings.page", "muted_servers", "true", "");
    fake.set_widget("settings.page", "muted_channels", "true", "");
    assert!(!logged(&mut fake, "3", "discord:10:11", "7"), "a muted guild");
    assert!(!logged(&mut fake, "4", "discord:20:22", "7"), "a muted channel");
    assert!(logged(&mut fake, "5", "discord:20:21", "7"));
    fake.set_widget("settings.page", "webhooks", "true", "");
    fake.event("message_create", Some("discord:20:21"), Some("8"), false,
        json!({ "id": "6", "room": "discord:20:21", "body": "hook", "at": 1, "webhook": true, "author": { "id": "8", "name": "Hook" } }));
    fake.event("message_delete", Some("discord:20:21"), None, false, json!({ "id": "6" }));
    assert!(!fake.storage["log"].as_array().unwrap().iter().any(|entry| entry["message"] == "6"), "Ignore Webhooks");
    // Ignore Self Edits: your own edit isn't logged.
    fake.event("message_create", Some("discord:20:21"), Some("me"), true, said("7", "discord:20:21", "me", "mine"));
    let mut fixed = said("7", "discord:20:21", "me", "mine, fixed");
    fixed["edited"] = json!(true);
    fake.event("message_update", Some("discord:20:21"), Some("me"), true, fixed);
    assert!(!fake.storage["log"].as_array().unwrap().iter().any(|entry| entry["message"] == "7"));
    // Attachment File Extensions: a .txt isn't kept, a .png is asked for.
    fake.event("message_delete", Some("discord:20:21"), None, false, json!({ "id": "8", "message": {
        "id": "8", "room": "discord:20:21", "body": "files", "at": 1, "author": { "id": "9", "name": "zed" },
        "attachments": [{ "id": "a", "name": "notes.txt", "bytes": 10, "media": "discord://a" }, { "id": "b", "name": "cat.png", "bytes": 10, "media": "discord://b" }] } }));
    let asked: Vec<String> = fake.called_with("media.get").iter().map(|p| p["url"].as_str().unwrap_or_default().to_owned()).collect();
    assert_eq!(asked, vec!["discord://b"], "only the listed kinds are fetched");
    // Save Messages off: nothing more goes in the log.
    fake.set_widget("settings.page", "save", "false", "");
    assert!(!logged(&mut fake, "9", "discord:20:21", "7"));
    let page = words(&fake.slots["settings.page"]);
    for row in ["What is logged", "Saved logs", "Deleted look", "Notifications", "Ignore Self Edits", "Ignore Webhooks", "Ignore Muted Guilds",
                "Attachment File Extensions", "Time Based Cleanup Minutes", "Clear Logs On Restart", "Import logs", "Toast On Edit"] {
        assert!(page.contains(row), "{row}: {page}");
    }
    fake.keep_drawings("message-logger-page");
    fake.assert_clean();
}

#[test]
fn import_logs_reads_an_exported_file() {
    let exported = json!([{ "kind": "deleted", "message": "500", "said": { "room": "discord:1:2", "author": "4", "name": "Old", "body": "from before", "at": 1 }, "when": 5 }]);
    let bytes = ports_harness::base64(exported.to_string().as_bytes());
    let mut fake = Fake::new("message-logger")
        .answer("http.read", move |_| ok(json!({ "data_base64": bytes.clone(), "eof": true })))
        .start();
    fake.click("settings.page", "import", "");
    assert_eq!(fake.last("files.open")["extensions"], json!(["json"]));
    fake.finish("files.open", ok(json!({ "opened": true, "body": 3 })));
    let log = fake.storage["log"].as_array().unwrap();
    assert_eq!(log.len(), 1);
    assert_eq!(log[0]["said"]["body"], "from before");
    assert!(fake.toasts.iter().any(|toast| toast == "Imported 1 logs"), "{:?}", fake.toasts);
}

#[test]
fn clear_logs_on_restart() {
    let mut fake = Fake::new("message-logger")
        .stored("config", json!({ "clear_on_start": true }))
        .stored("log", json!([{ "kind": "deleted", "message": "1", "said": { "room": "r", "author": "4", "name": "x", "body": "y", "at": 1 }, "when": 5 }]))
        .start();
    assert!(fake.storage.get("log").is_none());
    fake.assert_clean();
}

#[test]
fn a_preview_arriving_is_not_an_edit() {
    let mut fake = Fake::new("message-logger").start();
    let link = "https://klipy.com/gifs/dance";
    fake.event("message_create", Some("discord:1:2"), Some("42"), false, message("300", link));
    // The updates Discord sends when the link's preview arrives carry no
    // edited_timestamp, whatever words the host draws for the message.
    fake.event("message_update", Some("discord:1:2"), Some("42"), false, message("300", ""));
    fake.event("message_update", Some("discord:1:2"), Some("42"), false, message("300", link));
    let decoration = fake.decorate("discord:1:2", "300", "42", link, false);
    assert!(decoration.is_null(), "no (edited) line: {decoration}");
    assert!(fake.storage.get("log").and_then(|log| log.as_array().cloned()).unwrap_or_default().is_empty(), "nothing logged");
    // The same message really edited is logged.
    let mut real = message("300", "dance, edited");
    real["edited"] = json!(true);
    fake.event("message_update", Some("discord:1:2"), Some("42"), false, real);
    assert_eq!(fake.storage["log"].as_array().unwrap().len(), 1);
    assert_eq!(fake.storage["log"][0]["said"]["body"], link);
}

/// A deleted row Yapfast keeps goes from the channel's view once its history
/// is cleared (Vencord removes the message from the view), and an edited
/// message loses its earlier versions.
#[test]
fn clearing_history_hides_the_kept_rows() {
    let mut fake = Fake::new("message-logger").start();
    let room = "discord:1:2";
    for id in ["d:1", "d:2", "d:3"] {
        fake.event("message_create", Some(room), Some("5"), false, said(id, room, "5", "words"));
        fake.event("message_delete", Some(room), None, false, json!({ "id": id }));
    }
    // d:9 is deleted in another channel and never logged (a blocked person would do the same).
    fake.event("message_delete", Some("discord:1:9"), None, false, json!({ "id": "d:9" }));
    assert_eq!(fake.decorate(room, "d:1", "5", "words", false)["hide"], json!(null), "a deleted row shows until cleared");
    // Clear message history on one message.
    fake.menu_with("clear-history", "d:1", Some(room), None);
    assert_eq!(fake.decorate(room, "d:1", "5", "words", false)["hide"], json!(true));
    assert_eq!(fake.decorate(room, "d:2", "5", "words", false)["hide"], json!(null));
    assert_eq!(fake.storage["log"].as_array().unwrap().len(), 2);
    // Clear message log on a conversation menu: every deleted row of that channel, logged or not.
    fake.menu_with("clear-log", room, Some(room), None);
    for id in ["d:2", "d:3"] {
        assert_eq!(fake.decorate(room, id, "5", "words", false)["hide"], json!(true), "{id}");
    }
    assert_eq!(fake.decorate("discord:1:9", "d:9", "5", "words", false)["hide"], json!(null), "another channel's row stays");
    assert!(fake.storage["log"].as_array().unwrap().is_empty());
    // Clear logs: everything Yapfast kept, including the row that was never logged.
    fake.command("logger-clear", json!({}));
    assert_eq!(fake.decorate("discord:1:9", "d:9", "5", "words", false)["hide"], json!(true));
}

#[test]
fn clearing_an_edited_message_drops_its_versions() {
    let mut fake = Fake::new("message-logger").start();
    let room = "discord:1:2";
    fake.event("message_create", Some(room), Some("5"), false, said("d:7", room, "5", "one"));
    let mut two = said("d:7", room, "5", "two");
    two["edited"] = json!(true);
    fake.event("message_update", Some(room), Some("5"), false, two);
    assert_eq!(fake.storage["log"].as_array().unwrap().len(), 1);
    fake.menu_with("clear-history", "d:7", Some(room), None);
    assert!(fake.storage["log"].as_array().unwrap().is_empty());
    assert!(fake.storage["edits"].as_object().unwrap().is_empty());
    assert_eq!(fake.decorate(room, "d:7", "5", "two", false)["annotation"], json!(null));
}
