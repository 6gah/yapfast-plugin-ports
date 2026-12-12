//! Better Mutual Servers in the helper: the mutual servers from a person's
//! menu, in a dialog, each with its icon and, once asked about in turn, its
//! join date and roles. Yapfast's own profile already lists the servers, so
//! the plugin draws nothing on a profile.
use ports_harness::{Fake, ok};
use serde_json::{Value, json};

/// The words of a tree, the muted lines under list rows' names included.
fn words(tree: &Value) -> String {
    fn walk(value: &Value, out: &mut String) {
        match value {
            Value::Object(map) => map.values().for_each(|value| walk(value, out)),
            Value::Array(items) => items.iter().for_each(|item| walk(item, out)),
            _ => {}
        }
        if let Some(description) = value.get("description").and_then(Value::as_str) {
            out.push_str(description);
            out.push('\n');
        }
    }
    let mut out = ports_harness::words(tree);
    walk(tree, &mut out);
    out
}

const ADA: &str = "discord:175928847299117063";
const ICON: &str = "https://cdn.discordapp.com/icons/10/abc.png";

fn fake() -> ports_harness::Builder {
    Fake::new("better-mutual-servers")
        .answer("people.get", |_| ok(json!({ "id": ADA, "name": "Ada" })))
        .answer("app.locale", |_| ok(json!({ "locale": "en-GB", "utc_offset_minutes": 0 })))
        .answer("servers.list", |_| ok(json!([{ "id": "10", "name": "Rustaceans", "icon": ICON, "muted": false }, { "id": "20", "name": "Lovelace Fans", "muted": false }])))
        .answer("servers.details", |payload| {
            let roles = if payload["server"] == "10" { json!([{ "id": "1", "name": "Admin", "colour": 0xe74c3c, "position": 2, "permissions": "8", "mentionable": false, "managed": false }]) } else { json!([]) };
            ok(json!({ "roles": roles, "emojis": [], "stickers": [] }))
        })
        .answer("people.profile", |payload| match payload["server"].as_str() {
            None => ok(json!({ "id": "1", "name": "Ada", "username": "ada", "created_ms": 0,
                "mutual_servers": [{ "id": "10", "nick": "countess" }, { "id": "20" }] })),
            Some("10") => ok(json!({ "id": "1", "name": "Ada", "username": "ada", "created_ms": 0, "joined_ms": 1_709_424_000_000u64,
                "role_names": ["Admin", "Mod", "Helper"] })),
            Some(_) => ok(json!({ "id": "1", "name": "Ada", "username": "ada", "created_ms": 0, "joined_ms": 1_600_000_000_000u64, "role_names": [] })),
        })
}

#[test]
fn mutual_servers_with_roles_and_join_dates_in_a_dialog() {
    let mut fake = fake().start();
    assert!(fake.slots.get("profile.section").is_none(), "no button for everyone, and no section: Yapfast's own list stands on the profile");
    // The manifest names no profile event, so no profile wakes it (the harness refuses one).
    assert!(!include_str!("../../plugins/better-mutual-servers/yapfast-plugin.json").contains("profile_open"));
    assert!(fake.called_with("people.profile").is_empty(), "nothing read until the menu is used");
    fake.input(json!({ "kind": "widget", "slot": "settings.page", "id": "#opened", "value": "", "subject": "" }));
    let captions = sections_cover_every_setting(&fake.slots["settings.page"], "better-mutual-servers");
    assert_eq!(captions, ["The list", "Join dates and roles"]);
    fake.keep_drawings("better-mutual-servers");

    // Her menu's row opens the dialog; the profile, then each server in turn.
    fake.menu("mutual", ADA);
    let asked = fake.called_with("people.profile");
    assert_eq!(asked.len(), 3, "{asked:?}");
    assert_eq!(asked[1]["server"], "10");
    assert_eq!(asked[2]["server"], "20");
    let tree = fake.slots["dialog"].clone();
    let shown = words(&tree);
    assert!(shown.contains("Mutual Servers with Ada"), "{shown}");
    assert!(shown.contains("Rustaceans") && shown.contains("Joined 3 Mar 2024"), "{shown}");
    assert!(!shown.contains("countess"), "her nickname is in Yapfast's own Mutual Servers tab, not repeated here: {shown}");
    assert!(shown.contains("Admin") && shown.contains("Mod") && shown.contains("+1") && !shown.contains("\u{1f534}"), "{shown}");
    assert!(tree.to_string().contains("\"kind\":\"swatch\"") && tree.to_string().contains("#e74c3c"), "a role's dot is a swatch of its colour: {tree}");
    assert!(shown.contains("Lovelace Fans") && shown.contains("Joined 13 Sep 2020"), "{shown}");
    assert!(tree.to_string().contains("https://cdn.discordapp.com/icons/10/abc.png?size=64"), "the icon: {tree}");

    // Joined earliest first, five roles before +N.
    fake.change(json!({ "sort": "joined", "max_roles": 5 }));
    let dialog = words(&fake.slots["dialog"]);
    assert!(dialog.find("Lovelace").unwrap() < dialog.find("Rustaceans").unwrap(), "{dialog}");
    assert!(dialog.contains("Helper") && !dialog.contains("+1"), "{dialog}");

    // Icons can go.
    fake.change(json!({ "icons": false }));
    assert!(!fake.slots["dialog"].to_string().contains("discordapp"));
    fake.assert_clean();
}

#[test]
fn a_late_server_list_only_renames() {
    let mut fake = Fake::new("better-mutual-servers")
        .answer("people.get", |_| ok(json!({ "id": ADA, "name": "Ada" })))
        .answer("servers.list", |payload| ports_harness::pending(&payload.to_string()))
        .answer("people.profile", |payload| match payload["server"].as_str() {
            None => ok(json!({ "id": "1", "name": "Ada", "username": "ada", "created_ms": 0, "mutual_servers": [{ "id": "10" }] })),
            Some(_) => ok(json!({ "id": "1", "name": "Ada", "username": "ada", "created_ms": 0, "role_names": [] })),
        })
        .start();
    fake.menu("mutual", ADA);
    assert!(words(&fake.slots["dialog"]).contains("Server 10"), "the list hasn't come yet");
    fake.finish("servers.list", ok(json!([{ "id": "10", "name": "Rustaceans", "muted": false }])));
    let shown = words(&fake.slots["dialog"]);
    assert!(shown.contains("Rustaceans") && !shown.contains("Server 10"), "{shown}");
    assert_eq!(fake.called_with("servers.list").len(), 1, "a late list is never asked for again");
    fake.assert_clean();
}

#[test]
fn a_person_with_nothing_to_share_says_so() {
    let mut fake = Fake::new("better-mutual-servers")
        .answer("people.get", |_| ok(json!({ "id": ADA, "name": "Ada" })))
        .answer("servers.list", |_| ok(json!([])))
        .answer("people.profile", |_| ports_harness::denied("not someone with mutual servers"))
        .start();
    fake.menu("mutual", "me");
    assert!(words(&fake.slots["dialog"]).contains("not someone with mutual servers"));
    fake.assert_clean();
}

/// Every manifest setting is drawn once, in a section's form under a caption,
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
