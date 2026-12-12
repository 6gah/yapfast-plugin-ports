//! Show Roles In Chat in the helper: the member list and profiles say who has
//! which role, and the author line and member rows show the highest.
use ports_harness::{Fake, ok, words};
use serde_json::{Value, json};

fn fake() -> Fake {
    Fake::new("show-roles-in-chat")
        .answer("rooms.selected", |_| ok(json!({ "id": "discord:1001:2001", "name": "general", "network": "discord", "server": "1001" })))
        .answer("servers.details", |_| ok(json!({ "roles": [
            { "id": "201", "name": "Members", "position": 1, "permissions": "0", "mentionable": false, "managed": false },
            { "id": "203", "name": "Art", "colour": 0x2ecc71, "position": 3, "permissions": "0", "mentionable": false, "managed": false },
            { "id": "202", "name": "Moderator", "colour": 0x3498db, "position": 5, "permissions": "0", "mentionable": true, "managed": false }
        ], "emojis": [], "stickers": [] })))
        .answer("people.members", |_| ok(json!([
            { "id": "100", "name": "Ada", "roles": ["201", "202"] },
            { "id": "101", "name": "Bob", "roles": ["201"] },
            { "id": "102", "name": "Robo", "bot": true, "roles": ["202"] }
        ])))
        .answer("people.profile", |payload| ok(json!({ "id": payload["person"], "name": "Cy", "username": "cy", "created_ms": 1,
            "role_names": ["Art", "Members"], "mutual_servers": [], "mutual_friends": [], "connections": [], "activities": [] })))
        .answer("servers.list", |_| ok(json!([{ "id": "1001", "name": "Cats", "muted": false }])))
        .start()
}

fn author(decoration: &Value) -> Value {
    decoration["author"].clone()
}

#[test]
fn roles_beside_names() {
    let mut fake = fake();
    let ada = fake.decorate("discord:1001:2001", "d:1", "100", "hi", false);
    assert_eq!(author(&ada), json!([{ "text": "Moderator", "tone": "muted", "text_colour": "#3498db", "tooltip": "Moderator · role, #3498db" }]));
    assert_eq!(author(&fake.decorate("discord:1001:2001", "d:2", "101", "hey", false))[0]["text"], "Members");
    assert!(author(&fake.decorate("discord:1001:2001", "d:3", "102", "beep", false)).is_null(), "no bots by default");
    assert!(author(&fake.decorate("discord:@me:9", "d:4", "100", "dm", false)).is_null(), "no roles in a DM");

    // Someone the member list hasn't sent: their profile, read once.
    assert!(author(&fake.decorate("discord:1001:2001", "d:5", "104000000000000000", "new here", false)).is_null());
    assert_eq!(fake.last("people.profile"), json!({ "person": "104000000000000000", "server": "1001" }));
    assert_eq!(author(&fake.decorate("discord:1001:2001", "d:6", "104000000000000000", "again", false))[0]["text"], "Art");
    assert_eq!(fake.called_with("people.profile").len(), 1);

    let badge = fake.member_in("1001", "100", "Ada", false, &["201", "202"], &["Moderator", "Members"], true, "0");
    assert_eq!(badge, json!({ "text": "Moderator", "tone": "muted", "text_colour": "#3498db" }));
    fake.keep_drawings("show-roles-in-chat");

    fake.change(json!({ "which": "all", "owner": true, "user_id": "before", "dot": false }));
    let all = author(&fake.decorate("discord:1001:2001", "d:7", "100", "hi", false));
    let texts: Vec<&str> = all.as_array().unwrap().iter().map(|badge| badge["text"].as_str().unwrap()).collect();
    assert_eq!(texts, ["100", "Owner", "Moderator"]);
    assert!(all[2].get("text_colour").is_none(), "Use Role Color is off");
    fake.assert_clean();
}

#[test]
fn hidden_roles_and_servers() {
    let mut fake = fake();
    fake.decorate("discord:1001:2001", "d:1", "100", "hi", false);
    fake.menu("toggle-role", "1001:202");
    assert!(fake.toasts.last().unwrap().contains("Moderator is hidden"), "{:?}", fake.toasts);
    assert_eq!(fake.storage["lists"]["1001"][0]["name"], "Moderator");
    // A role of a server that isn't open: its menu names the server.
    fake.menu("toggle-role", "1002:203");
    assert_eq!(fake.last("servers.details")["server"], "1002");
    assert_eq!(fake.storage["lists"]["1002"][0]["name"], "Art");
    fake.menu("toggle-role", "1002:203");
    assert!(fake.storage["lists"].get("1002").is_none());
    assert_eq!(author(&fake.decorate("discord:1001:2001", "d:2", "100", "hi", false))[0]["text"], "Members");
    let captions = sections_cover_every_setting(&fake.slots["settings.page"], "show-roles-in-chat");
    assert_eq!(captions[..3], ["Where", "Which roles", "How it looks"], "{captions:?}");
    let page = words(&fake.slots["settings.page"]);
    assert!(page.contains("Roles hidden \u{b7} 1") && page.contains("Moderator") && fake.slots["settings.page"].to_string().contains(r#""description":"Cats""#), "{page}");

    fake.click("settings.page", "remove.1001.0", "");
    assert!(fake.storage["lists"].get("1001").is_none());
    fake.set_widget("settings.page", "pick-role", "Art", "");
    fake.click("settings.page", "add-role", "");
    assert_eq!(fake.storage["lists"]["1001"][0]["id"], "203");
    fake.change(json!({ "mode": "only" }));
    assert!(author(&fake.decorate("discord:1001:2001", "d:3", "100", "hi", false)).is_null(), "Ada has no listed role");

    fake.click("settings.page", "add-off", "");
    assert_eq!(fake.storage["off"][0]["id"], "1001");
    fake.change(json!({ "mode": "hide" }));
    assert!(author(&fake.decorate("discord:1001:2001", "d:4", "100", "hi", false)).is_null(), "off in this server");
    fake.assert_clean();
}

/// A failed servers.list answer is asked once, not on every event, and a setting change still works.
#[test]
fn failed_server_list_is_quiet() {
    let mut fake = Fake::new("show-roles-in-chat")
        .answer("rooms.selected", |_| ok(json!({ "id": "discord:1001:2001", "name": "general", "network": "discord", "server": "1001" })))
        .answer("servers.list", |_| json!({ "error": "no" }))
        .answer("servers.details", |_| json!({ "error": "no" }))
        .answer("people.members", |_| json!({ "error": "no" }))
        .start();
    fake.decorate("discord:1001:2001", "d:1", "100", "hi", false);
    fake.change(json!({ "everyone": true }));
    fake.change(json!({ "mode": "only" }));
    fake.assert_clean();
}

/// Every manifest setting is drawn once, in a section's form under a caption
/// (or, for the mode, the page's segmented control),
/// and the page has no catch-all form.
fn sections_cover_every_setting(page: &serde_json::Value, port: &str) -> Vec<String> {
    let manifest: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(ports_harness::folder(port).join("yapfast-plugin.json")).unwrap()).unwrap();
    let mut keys: Vec<String> = manifest["settings"].as_array().unwrap().iter().map(|s| s["key"].as_str().unwrap().to_owned()).collect();
    let mut drawn = Vec::new();
    let mut captions = Vec::new();
    for row in page["rows"].as_array().unwrap() {
        for cell in row["cells"].as_array().unwrap() {
            match cell["kind"].as_str() {
                Some("caption") => captions.push(cell["text"].as_str().unwrap().to_owned()),
                Some("settings_form") => {
                    let options = cell["options"].as_array().unwrap();
                    assert!(!options.is_empty(), "a form of every setting: {cell}");
                    drawn.extend(options.iter().map(|key| key.as_str().unwrap().to_owned()));
                }
                // The mode select is the page's own segmented control.
                Some("setting") if cell["cells"].as_array().into_iter().flatten().any(|c| c["kind"] == "segmented" && c["id"] == "seg.mode") => {
                    drawn.push("mode".to_owned());
                }
                _ => {}
            }
        }
    }
    let mut sorted = drawn.clone();
    sorted.sort();
    keys.sort();
    assert_eq!(sorted, keys, "each setting drawn once");
    captions
}
