//! Better Role Context in the helper: a role's menu finds the role's server,
//! copies its colour, opens its icon and shows its details.
use ports_harness::{Fake, ok, words};
use serde_json::{Value, json};

fn details(server: &str) -> Value {
    match server {
        "1001" => json!({ "permissions": "268435456", "roles": [
            { "id": "3001", "name": "Members", "position": 1, "permissions": "0", "mentionable": false, "managed": false },
            { "id": "3002", "name": "Moderator", "colour": 0x3498db, "icon": "https://cdn.discordapp.com/role-icons/3002/abc.png?size=64",
              "position": 5, "permissions": "1099511627782", "mentionable": true, "managed": false }
        ], "emojis": [], "stickers": [] }),
        _ => json!({ "permissions": "1024", "roles": [
            { "id": "3009", "name": "Elsewhere", "colour": 0x00ff00, "position": 2, "permissions": "0", "mentionable": false, "managed": true }
        ], "emojis": [], "stickers": [] }),
    }
}

fn fake() -> Fake {
    Fake::new("better-role-context")
        .answer("rooms.selected", |_| ok(json!({ "id": "discord:1001:2001", "name": "general", "network": "discord", "server": "1001" })))
        .answer("servers.details", |payload| ok(details(payload["server"].as_str().unwrap_or_default())))
        .answer("servers.list", |_| ok(json!([{ "id": "1001", "name": "Cats", "muted": false }, { "id": "1002", "name": "Dogs", "muted": false }])))
        .answer("people.members", |_| ok(json!([
            { "id": "100", "name": "Ada", "roles": ["3002", "3001"] },
            { "id": "101", "name": "Bob", "roles": ["3001"] }
        ])))
        .start()
}

#[test]
fn a_role_menu_copies_opens_and_explains() {
    let mut fake = fake();
    fake.menu("copy-colour", "1001:3002");
    assert_eq!(fake.last("servers.details")["server"], "1001");
    assert!(fake.called_with("servers.list").is_empty(), "the subject names the server: no hunt");
    assert_eq!(fake.last("clipboard.write")["text"], "#3498db");
    assert!(fake.toasts.last().unwrap().contains("#3498db"));

    fake.menu("details", "1001:3002");
    let shown = words(&fake.slots["dialog"]);
    for expected in ["Moderator", "#3498db", "Mentionable", "Kick Members", "Ban Members", "Timeout Members"] {
        assert!(shown.contains(expected), "{expected} in {shown}");
    }
    let dialog = fake.slots["dialog"].to_string();
    assert!(dialog.contains(r#""src":"https://cdn.discordapp.com/role-icons/3002/abc.png?size=64""#), "the icon is drawn: {dialog}");
    // The roles were read once, and are trusted for a minute.
    assert_eq!(fake.called_with("servers.details").len(), 1);

    fake.click("dialog", "copy-mention", "discord:1001:2001");
    assert_eq!(fake.last("clipboard.write")["text"], "<@&3002>");
    fake.keep_drawings("better-role-context");

    // View role icon: the icon at 128 px, as the original's image modal,
    // with Open in browser under it.
    fake.click("dialog", "view-icon", "discord:1001:2001");
    assert!(fake.slots["dialog"].to_string().contains("abc.png?size=128"), "{}", fake.slots["dialog"]);
    fake.click("dialog", "open-icon", "discord:1001:2001");
    assert_eq!(fake.last("open.url")["url"], "https://cdn.discordapp.com/role-icons/3002/abc.png");

    // View role members: who in the open member list has it, a click
    // opening their profile.
    fake.menu("members", "1001:3002");
    let shown = words(&fake.slots["dialog"]);
    assert!(shown.contains("Moderator : 1") && shown.contains("Ada") && !shown.contains("Bob"), "the member list: {shown}");
    fake.click("dialog", "open.100", "discord:1001:2001");
    assert_eq!(fake.last("ui.open_profile")["person"], "100");

    fake.menu("copy-colour", "1001:3001");
    assert!(fake.toasts.last().unwrap().contains("Members has no colour"));
    fake.assert_clean();
}

#[test]
fn a_role_of_another_server_is_found() {
    let mut fake = fake();
    fake.change(json!({ "colour_format": "rgb", "icon_format": "webp", "icon_size": "256" }));
    fake.menu("copy-colour", "3009");
    assert_eq!(fake.last("clipboard.write")["text"], "rgb(0, 255, 0)");
    let asked: Vec<Value> = fake.called_with("servers.details").iter().map(|payload| payload["server"].clone()).collect();
    assert_eq!(asked, [json!("1001"), json!("1002")]);
    fake.menu("details", "3009");
    let shown = words(&fake.slots["dialog"]);
    assert!(shown.contains("Managed") && shown.contains("In Dogs"), "{shown}");
    fake.menu("members", "3009");
    assert!(words(&fake.slots["dialog"]).contains("Open one of this server's channels"), "{}", words(&fake.slots["dialog"]));
    fake.menu("view-icon", "nothing-like-it");
    assert!(fake.toasts.last().unwrap().contains("isn't in any server"));
    fake.assert_clean();
}

#[test]
fn a_copy_too_late_for_the_click_offers_the_dialog() {
    // Finding the role's server took past the click's few seconds, so the
    // clipboard is refused: the details dialog, whose buttons copy, opens.
    let mut fake = Fake::new("better-role-context")
        .answer("rooms.selected", |_| ok(json!({ "id": "discord:1001:2001", "name": "general", "network": "discord", "server": "1001" })))
        .answer("servers.details", |payload| ok(details(payload["server"].as_str().unwrap_or_default())))
        .answer("clipboard.write", |_| ports_harness::denied("`clipboard.write` needs a recent click"))
        .start();
    fake.menu("copy-id", "3002");
    assert!(!fake.called_with("clipboard.write").is_empty());
    let shown = words(&fake.slots["dialog"]);
    assert!(shown.contains("Moderator") && shown.contains("Copy ID"), "{shown}");
    assert!(fake.toasts.iter().all(|toast| !toast.contains("Copied")), "{:?}", fake.toasts);
    fake.assert_clean();
}

#[test]
fn a_role_names_its_server_and_edit_opens_its_settings() {
    let mut fake = fake();
    // The menu says 1002 though 1001 is open: only 1002 is read, no hunt.
    fake.menu("copy-colour", "1002:3009");
    assert_eq!(fake.called_with("servers.details").iter().map(|p| p["server"].clone()).collect::<Vec<_>>(), [json!("1002")]);
    assert!(fake.called_with("servers.list").is_empty());
    assert_eq!(fake.last("clipboard.write")["text"], "#00ff00");
    // A role that isn't in the server it names isn't hunted for elsewhere.
    fake.menu("copy-colour", "1002:3002");
    assert_eq!(fake.called_with("servers.details").len(), 1, "1002's roles are kept");
    assert!(fake.toasts.last().unwrap().contains("isn't in its server"), "{:?}", fake.toasts);

    // Edit role: straight to the settings, no reading first.
    fake.clear();
    fake.menu("edit", "1001:3002");
    assert_eq!(fake.last("ui.open_role_settings"), json!({ "server": "1001", "role": "3002" }));
    assert!(fake.called_with("servers.details").is_empty());
    // Once the server's permissions are known, an account without Manage
    // Roles (1002's permissions: 1024) is told, and the dialog has no Edit.
    fake.menu("details", "1002:3009");
    assert!(!words(&fake.slots["dialog"]).contains("Edit role"));
    fake.clear();
    fake.menu("edit", "1002:3009");
    assert!(fake.called_with("ui.open_role_settings").is_empty());
    assert!(fake.toasts.last().unwrap().contains("Manage Roles"), "{:?}", fake.toasts);
    // Where it may, the dialog's button opens the settings too.
    fake.menu("details", "1001:3002");
    assert!(words(&fake.slots["dialog"]).contains("Edit role"));
    fake.click("dialog", "edit", "discord:1001:2001");
    assert_eq!(fake.last("ui.open_role_settings"), json!({ "server": "1001", "role": "3002" }));
    // Outside a server there is nothing to open.
    fake.menu("edit", "3002");
    assert!(fake.toasts.last().unwrap().contains("from a server's profile"), "{:?}", fake.toasts);
    fake.assert_clean();
}
