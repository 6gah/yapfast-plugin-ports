//! Permissions Viewer in the helper: View permissions on a member's, a
//! channel's, a server's and a role's menu opens one window (a drop-down of
//! what to look at, a search, each permission allowed or denied with the role
//! that gives it), and a member's profile can list their permissions.
use ports_harness::real;
use ports_harness::{Fake, ok, words};
use serde_json::{Value, json};

const GUILD: &str = real::GUILD;
const ROOM_NAME: &str = "general";
const ADA: &str = real::ALICE;
const BOB: &str = real::BOB;
const ADMIN_ROLE: &str = "1300000000000000050";
const MODS: &str = "1300000000000000040";
const HELPERS: &str = "1300000000000000030";

// Permission bits as Discord numbers them.
const KICK: u64 = 1 << 1;
const BAN: u64 = 1 << 2;
const ADMIN: u64 = 1 << 3;
const MANAGE_ROLES: u64 = 1 << 28;
const VIEW: u64 = 1 << 10;
const SEND: u64 = 1 << 11;
const EMBED: u64 = 1 << 14;
const SPEAK: u64 = 1 << 21;

fn details() -> Value {
    json!({
        "owner": BOB,
        "permissions": (VIEW | SEND | KICK).to_string(),
        "roles": [
            { "id": ADMIN_ROLE, "name": "Admins", "colour": 0xe74c3c, "position": 3, "permissions": ADMIN.to_string(), "mentionable": false, "managed": false },
            { "id": MODS, "name": "Mods", "colour": 0x2ecc71, "icon": "https://cdn.discordapp.com/role-icons/40/m.webp", "position": 2, "permissions": (KICK | BAN | MANAGE_ROLES).to_string(), "mentionable": false, "managed": false },
            { "id": HELPERS, "name": "Helpers", "position": 1, "permissions": EMBED.to_string(), "mentionable": false, "managed": false },
            { "id": GUILD, "name": "@everyone", "position": 0, "permissions": (VIEW | SEND).to_string(), "mentionable": false, "managed": false }
        ],
        "emojis": [], "stickers": []
    })
}

fn builder() -> ports_harness::Builder {
    let room = real::room(GUILD, real::CHANNEL);
    let view = real::room_view(&room, ROOM_NAME);
    let selected = view.clone();
    let named = view.clone();
    Fake::new("permissions-viewer")
        .answer("rooms.selected", move |_| ok(selected.clone()))
        .answer("rooms.get", move |_| ok(named.clone()))
        .answer("servers.list", |_| ok(json!([{ "id": GUILD, "name": "Den", "icon": "https://cdn.discordapp.com/icons/1/a.webp", "muted": false, "permissions": "0" }])))
        .server_details(details())
        .answer("people.member", |payload| match payload["person"].as_str() {
            Some(person) if person == ADA => ok(json!({ "id": ADA, "name": "Ada", "avatar": "https://cdn.discordapp.com/avatars/1/a.webp", "roles": [MODS, HELPERS] })),
            Some(person) if person == BOB => ok(json!({ "id": BOB, "name": "Bob", "roles": [] })),
            _ => ok(Value::Null),
        })
        .answer("people.profile", |_| ok(json!({ "id": "3", "name": "Cy", "role_names": ["Helpers"], "mutual_servers": [] })))
        .answer("people.get", |payload| ok(json!({ "id": payload["person"], "name": "Dee", "avatar": "https://cdn.discordapp.com/avatars/2/d.webp" })))
}

fn fake() -> Fake {
    builder().room_overwrites(vec![], "0", false).start()
}

/// How the window marks a permission: `check`, `close`, or none for a neutral row.
fn mark(fake: &Fake, title: &str) -> Option<String> {
    fn rows(value: &Value, title: &str, found: &mut Option<String>) {
        match value {
            Value::Object(map) => {
                if let Some(cells) = map.get("cells").and_then(Value::as_array)
                    && cells.get(1).is_some_and(|cell| cell["text"] == title)
                {
                    *found = cells[0]["icon"].as_str().map(str::to_owned);
                }
                map.values().for_each(|inner| rows(inner, title, found));
            }
            Value::Array(list) => list.iter().for_each(|inner| rows(inner, title, found)),
            _ => {}
        }
    }
    let mut found = None;
    rows(&fake.slots["dialog"], title, &mut found);
    found
}

fn dialog(fake: &Fake) -> String {
    words(&fake.slots["dialog"])
}

#[test]
fn starts_with_no_settings() {
    let fake = Fake::new("permissions-viewer").start();
    assert!(fake.slots.contains_key("settings.page"));
    assert!(!fake.slots.contains_key("dialog"));
    fake.assert_clean();
}

#[test]
fn a_servers_menu_lists_each_role_with_what_it_allows() {
    let mut fake = fake();
    fake.menu("server", &real::menu_server(GUILD));
    assert_eq!(fake.last("servers.details")["server"], GUILD);
    let shown = dialog(&fake);
    assert!(shown.contains("Den permissions"), "{shown}");
    // The first thing to look at is the account's own permissions, then the roles.
    assert!(shown.contains("You") && shown.contains("Your account"), "{shown}");
    assert!(shown.contains("View Channels") && shown.contains("Kick, Approve, and Reject Members"), "{shown}");
    assert_eq!(mark(&fake, "Kick, Approve, and Reject Members").as_deref(), Some("check"));
    assert_eq!(mark(&fake, "Ban Members").as_deref(), Some("close"), "the account may not ban");
    let tree = fake.slots["dialog"].to_string();
    assert!(tree.contains("\"kind\":\"dropdown\"") && tree.contains("\"Mods\"") && tree.contains("role-icons/40"), "roles, with their icons: {tree}");

    // Pick the Mods role: Kick, Ban and Manage Roles, nothing denied (a role lists what it gives).
    fake.set_widget("dialog", "pick", "Mods", GUILD);
    let shown = dialog(&fake);
    assert!(shown.contains("Role") && shown.contains("Ban Members") && shown.contains("Manage Roles"), "{shown}");
    assert_eq!(mark(&fake, "Ban Members").as_deref(), Some("check"));
    assert_eq!(mark(&fake, "View Channels").as_deref(), None, "a role lists only what it gives");
    assert!(!shown.contains("Speak"), "{shown}");
    // Neutral permissions are listed on request, in the muted ink.
    fake.set_widget("dialog", "neutral", "true", GUILD);
    assert_eq!(fake.last("settings.set"), json!({ "key": "show_neutral", "value": true }), "the toggle is the plugin's setting");
    assert!(dialog(&fake).contains("View Channels"));
    // A search over the permissions.
    fake.set_widget("dialog", "pfind", "ban", GUILD);
    let shown = dialog(&fake);
    assert!(shown.contains("Ban Members") && !shown.contains("Manage Roles"), "{shown}");
    // Copy ID, as the original's list menu.
    fake.click("dialog", "copy", GUILD);
    assert_eq!(fake.last("clipboard.write")["text"], MODS);
    fake.keep_drawings("permissions-viewer-server");
    fake.assert_clean();
}

#[test]
fn the_roles_are_read_once_a_minute_and_the_dropdown_is_searchable() {
    let mut fake = fake();
    fake.menu("server", &real::menu_server(GUILD));
    fake.menu("server", &real::menu_server(GUILD));
    assert_eq!(fake.called_with("servers.details").len(), 1, "the second window trusts the first reading");
    fake.set_widget("dialog", "find", "help", GUILD);
    let tree = fake.slots["dialog"].to_string();
    assert!(tree.contains("Helpers") && !tree.contains("\"Mods\""), "{tree}");
    fake.set_widget("dialog", "find", "zzz", GUILD);
    assert!(dialog(&fake).contains("Nothing matches"));
}

#[test]
fn a_roles_menu_opens_its_server_on_that_role() {
    let mut fake = fake();
    fake.menu("role", &real::menu_role(Some(GUILD), MODS));
    let shown = dialog(&fake);
    assert!(shown.contains("Ban Members") && shown.contains("Manage Roles"), "Mods is the role shown: {shown}");
    assert!(!shown.contains("View Channels"), "{shown}");
}

#[test]
fn a_members_menu_gives_the_combined_permissions_and_who_grants_each() {
    let mut fake = fake();
    fake.menu("user", &real::menu_person(ADA));
    assert_eq!(fake.last("people.member"), json!({ "server": GUILD, "person": ADA }));
    let shown = dialog(&fake);
    assert!(shown.contains("Ada permissions") && shown.contains("Effective permissions"), "{shown}");
    assert!(shown.contains("Ban Members") && shown.contains("Embed Links") && shown.contains("Mods"), "granted by the role that has it: {shown}");
    // Everything their roles don't give is denied: Speak shows as a close mark.
    let tree = fake.slots["dialog"].to_string();
    assert!(tree.contains("\"icon\":\"close\"") && tree.contains("Granted by Mods"), "{tree}");
    // @everyone's View Channels is theirs, credited to @everyone.
    assert!(tree.contains("Granted by @everyone"), "{tree}");
    // The drop-down: effective, in the open channel, then their roles (no Admins), @everyone last.
    for expected in ["Effective permissions", "In #general", "Mods", "Helpers", "@everyone"] {
        assert!(tree.contains(expected), "{expected} in {tree}");
    }
    assert!(!tree.contains("Admins"), "{tree}");
    assert_eq!(fake.called_with("rooms.overwrites").len(), 1, "one read for the open channel");
    fake.keep_drawings("permissions-viewer-member");
    fake.assert_clean();
}

#[test]
fn the_sort_setting_chooses_the_role_that_gets_the_credit() {
    let mut fake = fake();
    fake.menu("user", &real::menu_person(ADA));
    assert!(fake.slots["dialog"].to_string().contains("Granted by Mods, @everyone") || fake.slots["dialog"].to_string().contains("Granted by Mods"));
    fake.change(json!({ "permissions_sort_order": "lowest" }));
    fake.menu("user", &real::menu_person(ADA));
    let tree = fake.slots["dialog"].to_string();
    // View Channels: @everyone is the lowest role, so it comes first.
    assert!(tree.contains("Granted by @everyone"), "{tree}");
}

#[test]
fn the_open_channels_overwrites_are_worked_in_in_discords_order() {
    let room = real::room(GUILD, real::CHANNEL);
    let mut fake = builder()
        .room_overwrites(
            vec![
                json!({ "id": GUILD, "kind": "role", "allow": "0", "deny": SEND.to_string() }),
                json!({ "id": HELPERS, "kind": "role", "allow": SPEAK.to_string(), "deny": "0" }),
                json!({ "id": ADA, "kind": "member", "allow": SEND.to_string(), "deny": BAN.to_string() }),
            ],
            "0",
            false,
        )
        .start();
    fake.menu("user", &real::menu_person(ADA));
    fake.set_widget("dialog", "pick", "In #general", GUILD);
    let shown = dialog(&fake);
    // Speak is allowed by Helpers' overwrite, Send is allowed again by their own, Ban is denied by it.
    assert!(shown.contains("Speak") && shown.contains("Send Messages and Create Posts"), "{shown}");
    let tree = fake.slots["dialog"].to_string();
    assert!(tree.contains("\"text\":\"Ban Members\""), "{tree}");
    let ban = tree.find("Ban Members").unwrap();
    assert!(tree[..ban].rfind("\"icon\":\"close\"").is_some_and(|close| ban - close < 200), "Ban Members is denied here: {tree}");
    // Off: no extra read and no extra view.
    fake.change(json!({ "channel_effective": false }));
    fake.clear();
    fake.menu("user", &real::menu_person(ADA));
    assert!(fake.called_with("rooms.overwrites").is_empty());
    assert!(!fake.slots["dialog"].to_string().contains("In #general"));
}

#[test]
fn the_owner_has_every_permission_and_the_server_owner_view() {
    let mut fake = fake();
    fake.menu("user", &real::menu_person(BOB));
    let shown = dialog(&fake);
    assert!(shown.contains("Bob permissions") && shown.contains("Server owner") && shown.contains("Administrator"), "{shown}");
    assert!(shown.contains("Ban Members") && shown.contains("Speak"), "every permission: {shown}");
    assert!(!fake.slots["dialog"].to_string().contains("In #general"), "no overwrite applies to the owner");
}

#[test]
fn a_member_the_list_hasnt_got_is_read_from_their_profile() {
    let mut fake = fake();
    fake.menu("user", &real::menu_person(real::ME));
    assert_eq!(fake.last("people.profile")["server"], GUILD);
    let shown = dialog(&fake);
    assert!(shown.contains("Cy permissions") || shown.contains("Embed Links"), "their roles by name: {shown}");
    assert!(shown.contains("Embed Links"), "{shown}");
}

#[test]
fn a_channels_menu_lists_its_overwrites_with_allow_and_deny() {
    let room = real::room(GUILD, real::CHANNEL);
    let mut fake = builder()
        .room_overwrites(
            vec![
                json!({ "id": GUILD, "kind": "role", "allow": "0", "deny": SEND.to_string() }),
                json!({ "id": MODS, "kind": "role", "allow": SEND.to_string(), "deny": SPEAK.to_string() }),
                json!({ "id": "888", "kind": "member", "allow": EMBED.to_string(), "deny": "0" }),
            ],
            (VIEW | SEND).to_string().as_str(),
            false,
        )
        .start();
    fake.menu("channel", &room);
    assert_eq!(fake.last("rooms.overwrites")["room"], room);
    assert_eq!(fake.last("people.get")["person"], "888");
    let tree = fake.slots["dialog"].to_string();
    let shown = dialog(&fake);
    assert!(shown.contains("#general permissions") && shown.contains("You here"), "{shown}");
    for expected in ["@everyone", "Mods", "Dee"] {
        assert!(tree.contains(expected), "{expected} in {tree}");
    }
    // Mods first (a role by position), @everyone's overwrite after the roles, members last.
    assert!(tree.find("\"Mods\"").unwrap() < tree.find("\"@everyone\"").unwrap() && tree.find("\"@everyone\"").unwrap() < tree.find("Dee").unwrap(), "{tree}");
    // The @everyone overwrite denies Send Messages.
    fake.set_widget("dialog", "pick", "@everyone", GUILD);
    let tree = fake.slots["dialog"].to_string();
    let send = tree.find("Send Messages and Create Posts").unwrap();
    assert!(tree[..send].rfind("\"icon\":\"close\"").is_some_and(|close| send - close < 200), "{tree}");
    // The member's allow.
    fake.set_widget("dialog", "pick", "Dee", GUILD);
    assert!(dialog(&fake).contains("Embed Links") && dialog(&fake).contains("Member"));
    fake.keep_drawings("permissions-viewer-channel");
    fake.assert_clean();
}

#[test]
fn a_channel_with_nothing_overwritten_says_so() {
    let room = real::room(GUILD, real::CHANNEL);
    let mut fake = builder().room_overwrites(vec![json!({ "id": GUILD, "kind": "role", "allow": "0", "deny": "0" })], "0", false).start();
    fake.menu("channel", &room);
    assert!(fake.toasts.last().is_some_and(|toast| toast.contains("#general has no permission overrides")), "{:?}", fake.toasts);
    assert!(!fake.slots.contains_key("dialog"));
}

#[test]
fn a_failed_read_says_why_quietly() {
    let mut fake = Fake::new("permissions-viewer").answer("servers.details", |_| json!({ "error": { "message": "not your server" } })).start();
    fake.menu("server", &real::menu_server(GUILD));
    assert!(dialog(&fake).contains("Couldn't read the permissions"), "{}", dialog(&fake));
    assert!(fake.slots["dialog"].to_string().contains("not your server"), "{}", fake.slots["dialog"]);
    // A member's menu with no conversation open asks to open one.
    fake.menu("user", &real::menu_person(ADA));
    assert!(fake.toasts.last().is_some_and(|toast| toast.contains("Open a server")), "{:?}", fake.toasts);
    fake.assert_clean();
}

#[test]
fn a_profile_lists_the_members_permissions() {
    let mut fake = fake();
    fake.profile_open_full(ADA, Some(GUILD));
    let section = fake.person_slot("profile.section", ADA).expect("a section for them").to_string();
    for expected in ["Permissions", "Ban Members", "Embed Links", "Granted by Mods", "Granted by Helpers", "Granted by @everyone", "Details"] {
        assert!(section.contains(expected), "{expected} in {section}");
    }
    // Their role's own colour on the dot.
    assert!(section.contains("#2ecc71"), "{section}");
    // Details opens the window on them.
    fake.click("profile.section", "details", ADA);
    assert!(dialog(&fake).contains("Ada permissions"));
    // One more read for the roles, none for the second profile.
    assert_eq!(fake.called_with("servers.details").len(), 1);
    fake.keep_drawings("permissions-viewer-profile");
    fake.assert_clean();
}

#[test]
fn the_profile_settings_change_what_shows() {
    let mut fake = fake();
    fake.change(json!({ "popout_which": "key" }));
    fake.profile_open(ADA, Some(GUILD));
    let section = fake.person_slot("profile.section", ADA).expect("a section").to_string();
    assert!(section.contains("Ban Members") && !section.contains("Embed Links") && !section.contains("View Channels"), "{section}");

    fake.change(json!({ "popout_where": "full" }));
    fake.profile_open(BOB, Some(GUILD));
    assert!(fake.person_slot("profile.section", BOB).is_none(), "a card has none when only the full profile shows it");
    fake.profile_open_full(BOB, Some(GUILD));
    let section = fake.person_slot("profile.section", BOB).expect("the full profile has one").to_string();
    assert!(section.contains("Server owner"), "{section}");

    fake.change(json!({ "popouts": false }));
    fake.profile_open_full(ADA, Some(GUILD));
    assert!(fake.person_slot("profile.section", ADA).is_none());
    fake.assert_clean();
}

#[test]
fn a_profile_outside_a_server_has_no_section() {
    let mut fake = fake();
    fake.profile_open(ADA, None);
    assert!(fake.person_slot("profile.section", ADA).is_none());
    assert!(fake.called_with("people.member").is_empty());
}

#[test]
fn the_menu_rows_follow_the_menu_setting() {
    let fake = Fake::new("permissions-viewer").start();
    let menus = fake.manifest["menus"].as_array().unwrap();
    for target in ["user", "user_profile", "channel", "server", "server_header", "role"] {
        assert!(menus.iter().any(|menu| menu["target"] == target && menu["label"] == "View permissions" && menu["icon"] == "shield"), "{target}");
    }
    assert!(menus.iter().all(|menu| menu["when"]["setting"]["setting"] == "context_menus"));
}
