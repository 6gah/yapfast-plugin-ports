//! Mod View in the helper: the "Open in Mod View" row on a person's menu
//! (drawn only where the account can moderate), and the panel it opens in the
//! `aside` slot: the member's timeout, signals, activity counts, moderation
//! permissions, roles and join dates, and the moderation buttons (Kick, Ban,
//! Time out, quick timeouts, Remove timeout, roles) with their confirmations.
use ports_harness::real;
use ports_harness::{Fake, ok, words};
use serde_json::{Value, json};

const ADA: &str = "discord:175928847299117063";
const SERVER: &str = "10";
const ROOM: &str = "discord:10:20";

// Permission bits as Discord numbers them.
const KICK: u64 = 1 << 1;
const BAN: u64 = 1 << 2;
const ADMIN: u64 = 1 << 3;
const MANAGE_ROLES: u64 = 1 << 28;
const VIEW: u64 = 1 << 10;
const SEND: u64 = 1 << 11;

/// 2026-01-01 00:00 UTC, the fixture's clock.
const NOW: u64 = 1_767_225_600_000;

fn roles() -> Value {
    json!([
        { "id": "50", "name": "Admin", "colour": 0xe74c3c, "position": 3, "permissions": ADMIN.to_string(), "mentionable": false, "managed": false },
        { "id": "40", "name": "Mods", "colour": 0x2ecc71, "position": 2, "permissions": (KICK | BAN | MANAGE_ROLES).to_string(), "mentionable": false, "managed": false },
        { "id": "30", "name": "Helpers", "position": 1, "permissions": "0", "mentionable": false, "managed": false },
        { "id": "10", "name": "@everyone", "position": 0, "permissions": (VIEW | SEND).to_string(), "mentionable": false, "managed": false }
    ])
}

/// A moderator's account, Ada a Mod and a Helper who joined on 2025-07-30.
fn fake_with(account_bits: u64, member: Value) -> ports_harness::Builder {
    Fake::new("mod-view-lite")
        .answer("app.locale", |_| ok(json!({ "locale": "en-GB", "utc_offset_minutes": 0 })))
        .answer("rooms.selected", |_| ok(json!({ "id": ROOM, "name": "general", "network": "discord", "server": SERVER, "dm": false })))
        .answer("rooms.list", |_| ok(json!([{ "id": ROOM, "name": "general", "network": "discord", "server": SERVER, "dm": false }])))
        .answer("servers.list", move |_| ok(json!([{ "id": SERVER, "name": "Rustaceans", "muted": false, "permissions": account_bits.to_string() }])))
        .answer("servers.details", |_| ok(json!({ "roles": roles(), "emojis": [], "stickers": [], "permissions": "0" })))
        .answer("people.member", move |_| ok(member.clone()))
        .answer("people.profile", |_| {
            ok(json!({ "id": "175928847299117063", "name": "Ada", "username": "ada", "created_ms": 1_753_876_800_000u64,
                       "joined_ms": 1_757_894_400_000u64, "role_names": ["Mods", "Helpers"], "mutual_servers": [] }))
        })
}

fn ada() -> Value {
    json!({ "id": ADA, "name": "Ada", "display_name": "Ada L.", "avatar": "https://cdn.discordapp.com/avatars/1/a.png",
            "roles": ["10", "40", "30"], "server": SERVER, "presence": "online" })
}

fn search_answer(payload: &Value) -> Value {
    let query = payload["query"].as_str().unwrap_or_default();
    let total = if query.ends_with("has:link") {
        4
    } else if query.ends_with("has:image") {
        2
    } else if query.ends_with("has:video") {
        1
    } else {
        18
    };
    ok(json!({ "total": total, "hits": [], "indexing": false }))
}

fn moderator() -> Fake {
    fake_with(KICK | BAN, ada()).answer("messages.search", |payload| search_answer(payload)).start()
}

/// Whether the tree has a caption (a section heading) with these words.
fn caption(tree: &Value, text: &str) -> bool {
    tree.to_string().contains(&format!("\"kind\":\"caption\",\"text\":\"{text}\""))
}

fn row_drawn(fake: &Fake) -> bool {
    fake.slots.get("menu.user").is_some_and(|tree| words(tree).contains("Open in Mod View"))
}

fn open(fake: &mut Fake) -> String {
    fake.click("menu.user", "open", ADA);
    words(&fake.slots["aside"])
}

#[test]
fn a_moderators_person_menu_gets_the_row_and_the_page_is_in_sections() {
    let mut fake = moderator();
    assert!(row_drawn(&fake), "Kick and Ban let the account open it");
    let row = fake.slots["menu.user"].to_string();
    assert!(row.contains("\"icon\":\"shield\"") && row.contains("\"id\":\"open\""), "{row}");
    assert!(fake.slots.get("aside").is_none(), "nothing opens by itself");
    assert!(fake.called_with("people.profile").is_empty() && fake.called_with("messages.search").is_empty(), "nothing is read until the row is used");

    fake.click("settings.page", "#opened", "");
    let page = fake.slots["settings.page"].to_string();
    for caption in ["Where it shows", "What the panel shows", "Dates", "Servers"] {
        assert!(page.contains(caption), "{caption}: {page}");
    }
    assert!(page.contains("settings_form"), "{page}");
    fake.assert_clean();
}

#[test]
fn the_row_follows_what_the_account_may_do_where_it_is() {
    for (bits, shown) in [(0, false), (VIEW | SEND, false), (ADMIN, true), (KICK, true), (BAN, true), (1 << 40, true), (MANAGE_ROLES, true), (1 << 27, true), (1 << 5, true)] {
        let fake = fake_with(bits, ada()).start();
        assert_eq!(row_drawn(&fake), shown, "permissions {bits}");
    }
    // A DM has no moderators; the row goes.
    let fake = fake_with(ADMIN, ada())
        .answer("rooms.selected", |_| ok(json!({ "id": "discord:@me:5", "name": "Ada", "network": "discord", "dm": true })))
        .start();
    assert!(!row_drawn(&fake));
    fake.assert_clean();

    // Moving between servers re-reads the permissions.
    let bits = std::rc::Rc::new(std::cell::Cell::new(0u64));
    let seen = bits.clone();
    let mut fake = Fake::new("mod-view-lite")
        .answer("rooms.selected", |_| ok(json!({ "id": ROOM, "name": "general", "network": "discord", "server": SERVER, "dm": false })))
        .answer("servers.list", move |_| ok(json!([{ "id": SERVER, "name": "Rustaceans", "muted": false, "permissions": seen.get().to_string() }])))
        .start();
    assert!(!row_drawn(&fake));
    bits.set(KICK);
    fake.event("room_selected", Some(ROOM), None, false, json!({ "id": ROOM, "name": "general", "network": "discord", "server": SERVER, "dm": false }));
    assert!(row_drawn(&fake), "a role was given: the next room shows the row");
    fake.assert_clean();
}

#[test]
fn only_where_you_can_moderate_can_be_turned_off_and_the_row_can_go() {
    let mut fake = fake_with(0, ada()).setting("only_mods", json!(false)).start();
    assert!(row_drawn(&fake), "off: every server shows it");
    fake.change(json!({ "menu_row": false }));
    assert!(!row_drawn(&fake), "the row is a setting");
    fake.change(json!({ "menu_row": true }));
    assert!(row_drawn(&fake));
    fake.assert_clean();
}

#[test]
fn servers_can_be_left_out_by_the_picker() {
    let fake = fake_with(ADMIN, ada())
        .stored("scope", json!({ "allow": false, "servers": [{ "id": SERVER, "name": "Rustaceans" }], "channels": [] }))
        .start();
    assert!(!row_drawn(&fake), "a server on the 'except' list has no row");
    let fake2 = fake_with(ADMIN, ada())
        .stored("scope", json!({ "allow": true, "servers": [{ "id": SERVER, "name": "Rustaceans" }], "channels": [] }))
        .start();
    assert!(row_drawn(&fake2), "a server on the 'only' list has it");
    fake.assert_clean();
    fake2.assert_clean();
}

#[test]
fn the_dialog_shows_who_they_are_and_what_the_server_knows() {
    let mut fake = moderator();
    let shown = open(&mut fake);
    for want in [
        "Mod View", "Ada L.", "ada", "Signals", "Server activity", "Messages", "Links", "Media", "Mod permissions",
        "Kick, Approve, and Reject Members", "Ban Members", "Manage Roles", "All Granted Permissions", "Roles", "Mods", "Helpers",
        "Account", "Discord Join Date", "30 July 2025", "Server Join Date", "15 September 2025",
    ] {
        if want == "Signals" {
            continue; // nothing flagged: no heading
        }
        assert!(shown.contains(want), "{want}: {shown}");
    }
    assert!(!shown.contains("Signals"), "no signal flagged, no empty heading: {shown}");
    assert!(!shown.contains("Admin") && !shown.contains("@everyone"), "roles they don't hold or @everyone aren't chips: {shown}");
    assert!(shown.find("Mods").unwrap() < shown.find("Helpers").unwrap(), "highest role first: {shown}");

    // Opening asks one search; Links and Media wait for their Count button.
    let tree = fake.slots["aside"].to_string();
    assert!(tree.contains("\"text\":\"18\"") && tree.contains("\"id\":\"count\""), "{tree}");
    assert_eq!(fake.called_with("messages.search").len(), 1, "one search on open");
    fake.click("aside", "count", ADA);
    // The counts: messages 18, links 4, media = 2 pictures + 1 video.
    let tree = fake.slots["aside"].to_string();
    assert!(tree.contains("\"text\":\"18\"") && tree.contains("\"text\":\"4\"") && tree.contains("\"text\":\"3\""), "{tree}");
    // Elevated permissions are red, the rest are not.
    assert!(tree.contains("\"tone\":\"danger\""));
    // Roles are dots of their colours; a role with none is Discord's grey.
    assert!(tree.contains("#2ecc71") && tree.contains("#99aab5"), "{tree}");
    // The avatar is a round 80 px picture.
    assert!(tree.contains("https://cdn.discordapp.com/avatars/1/a.png") && tree.contains("\"round\":true") && tree.contains("\"width\":80"), "{tree}");
    // Their menu's subject is who it is about.
    let asked = fake.called_with("people.member");
    assert_eq!(asked, [json!({ "server": SERVER, "person": ADA })]);
    assert_eq!(fake.called_with("people.profile"), [json!({ "person": ADA, "server": SERVER })]);
    assert_eq!(fake.called_with("servers.details"), [json!({ "server": SERVER })]);
    // The searches: place is the server, who is by id.
    let queries: Vec<String> = fake.called_with("messages.search").iter().map(|call| call["query"].as_str().unwrap().to_owned()).collect();
    assert_eq!(
        queries,
        ["from:175928847299117063", "from:175928847299117063 has:link", "from:175928847299117063 has:image", "from:175928847299117063 has:video"],
        "the Count press asks the other three"
    );
    assert!(fake.called_with("messages.search").iter().all(|call| call["place"] == SERVER));
    fake.assert_clean();
}

#[test]
fn the_counts_are_asked_one_at_a_time_and_say_so_while_they_wait() {
    let mut fake = fake_with(KICK, ada()).start();
    fake.click("menu.user", "open", ADA);
    assert_eq!(fake.waiting("messages.search").len(), 1, "one search at a time");
    assert!(words(&fake.slots["aside"]).contains('…'), "waiting counts say so");
    fake.finish("messages.search", ok(json!({ "total": 18, "hits": [], "indexing": false })));
    assert!(fake.waiting("messages.search").is_empty(), "Links and Media wait for the button");
    fake.click("aside", "count", ADA);
    assert_eq!(fake.waiting("messages.search").len(), 1);
    // Links are still being indexed by Discord.
    fake.finish("messages.search", ok(json!({ "total": 0, "hits": [], "indexing": true })));
    fake.finish("messages.search", total_of(2));
    fake.finish("messages.search", total_of(1));
    let tree = fake.slots["aside"].to_string();
    assert!(tree.contains("Indexing") && tree.contains("\"text\":\"18\"") && tree.contains("\"text\":\"3\""), "{tree}");
    assert!(fake.waiting("messages.search").is_empty());
    fake.assert_clean();
}

fn total_of(total: u64) -> Value {
    ok(json!({ "total": total, "hits": [], "indexing": false }))
}

#[test]
fn a_failed_call_is_quiet_and_the_rest_still_draws() {
    let mut fake = Fake::new("mod-view-lite")
        .answer("rooms.selected", |_| ok(json!({ "id": ROOM, "name": "general", "network": "discord", "server": SERVER, "dm": false })))
        .answer("servers.list", |_| ok(json!([{ "id": SERVER, "name": "Rustaceans", "muted": false, "permissions": KICK.to_string() }])))
        .answer("servers.details", |_| json!({ "error": { "message": "no such server" } }))
        .answer("people.member", |_| ok(Value::Null))
        .answer("people.profile", |_| json!({ "error": { "message": "profile refused" } }))
        .answer("messages.search", |_| json!({ "error": { "message": "rate limited" } }))
        .start();
    let shown = open(&mut fake);
    assert!(shown.contains("Mod View") && shown.contains("175928847299117063"), "named by their id when nothing else is known: {shown}");
    assert!(shown.contains("Their permissions couldn't be read") && shown.contains("Unknown"), "{shown}");
    assert!(shown.contains("Discord Join Date"), "an account's age comes from its id: {shown}");
    let tree = fake.slots["aside"].to_string();
    assert!(tree.contains("rate limited") && tree.contains("profile refused"), "the reasons are in tooltips: {tree}");
    assert!(fake.toasts.is_empty() && fake.notices.is_empty(), "a failed call says nothing aloud");
    fake.assert_clean();
}

#[test]
fn a_new_account_is_flagged_and_the_age_is_a_setting() {
    // An account made two days before the fixture's clock.
    let made = NOW - 2 * 86_400_000;
    let id = (((made - 1_420_070_400_000) << 22) + 1).to_string();
    let person = format!("discord:{id}");
    let (profile_id, subject) = (id.clone(), person.clone());
    let mut fake = Fake::new("mod-view-lite")
        .answer("rooms.selected", |_| ok(json!({ "id": ROOM, "name": "general", "network": "discord", "server": SERVER, "dm": false })))
        .answer("servers.list", |_| ok(json!([{ "id": SERVER, "name": "Rustaceans", "muted": false, "permissions": ADMIN.to_string() }])))
        .answer("servers.details", |_| ok(json!({ "roles": roles(), "emojis": [], "stickers": [] })))
        .answer("people.member", move |_| ok(json!({ "id": subject, "name": "Newbie", "roles": [], "server": SERVER })))
        .answer("people.profile", move |_| ok(json!({ "id": profile_id, "name": "Newbie", "username": "newbie", "created_ms": made, "mutual_servers": [] })))
        .answer("messages.search", |payload| search_answer(payload))
        .start();
    fake.click("menu.user", "open", &person);
    let shown = words(&fake.slots["aside"]);
    assert!(shown.contains("Signals") && shown.contains("New account") && shown.contains("2 days ago"), "{shown}");
    assert!(fake.slots["aside"].to_string().contains("\"tone\":\"warning\""));
    assert!(shown.contains("No Mod Permissions") && shown.contains("No Roles"), "{shown}");

    fake.change(json!({ "new_account_days": 1 }));
    fake.click("aside", "refresh", &person);
    assert!(!words(&fake.slots["aside"]).contains("New account"), "two days is not under one");
    fake.change(json!({ "new_account_days": 0 }));
    fake.click("aside", "refresh", &person);
    assert!(!words(&fake.slots["aside"]).contains("New account"));
    fake.change(json!({ "new_account_days": 7, "signals": false }));
    fake.click("aside", "refresh", &person);
    assert!(!words(&fake.slots["aside"]).contains("Signals"));
    fake.assert_clean();
}

#[test]
fn a_timeout_counts_down_while_the_panel_is_open() {
    let until = NOW + 2 * 3_600_000 + 3 * 60_000 + 10_000;
    let mut fake = fake_with(KICK, json!({ "id": ADA, "name": "Ada", "roles": ["40"], "server": SERVER, "timed_out_until": until }))
        .answer("messages.search", |payload| search_answer(payload))
        .start();
    let shown = open(&mut fake);
    assert!(shown.contains("Timed Out · 2h 3m 10s left"), "{shown}");
    assert!(fake.slots["aside"].to_string().contains("\"tone\":\"danger\""));
    assert_eq!(fake.called_with("timers.every"), [json!({ "interval_ms": 1000, "tag": "tick" })], "one timer, only while it's open");

    fake.tick("tick");
    assert!(words(&fake.slots["aside"]).contains("Timed Out"), "drawn again on a tick");
    fake.event("room_selected", Some("discord:99:1"), None, false, real::room_view("discord:99:1", "other"));
    assert!(fake.slots.get("aside").is_none(), "another server's channel takes the panel away");
    assert_eq!(fake.called_with("timers.cancel").len(), 1, "and the timer");
    fake.assert_clean();

    // Counting down is a setting; the time is still shown once.
    let mut fake = fake_with(KICK, json!({ "id": ADA, "name": "Ada", "roles": [], "server": SERVER, "timed_out_until": until }))
        .setting("live_timeout", json!(false))
        .answer("messages.search", |payload| search_answer(payload))
        .start();
    let shown = open(&mut fake);
    assert!(shown.contains("Timed Out · 2h 3m 10s left"));
    assert!(fake.called_with("timers.every").is_empty(), "no countdown, no timer");
    // The timeout line can go altogether.
    fake.change(json!({ "timeout": false }));
    fake.click("aside", "refresh", ADA);
    assert!(!words(&fake.slots["aside"]).contains("Timed Out"));
    fake.assert_clean();

    // A timeout already over isn't shown.
    let mut fake = fake_with(KICK, json!({ "id": ADA, "name": "Ada", "roles": [], "server": SERVER, "timed_out_until": NOW - 1000 }))
        .answer("messages.search", |payload| search_answer(payload))
        .start();
    assert!(!open(&mut fake).contains("Timed Out"));
    fake.assert_clean();
}

#[test]
fn closing_the_panel_stops_the_countdown() {
    let until = NOW + 600_000;
    let mut fake = fake_with(KICK, json!({ "id": ADA, "name": "Ada", "roles": [], "server": SERVER, "timed_out_until": until }))
        .answer("messages.search", |payload| search_answer(payload))
        .start();
    open(&mut fake);
    assert_eq!(fake.called_with("timers.every").len(), 1);
    fake.input(json!({ "kind": "dismissed", "slot": "aside" }));
    assert_eq!(fake.called_with("timers.cancel"), [json!({ "tag": "tick" })]);
    fake.tick("tick");
    fake.assert_clean();
}

#[test]
fn every_permission_they_hold_is_on_its_own_page_with_what_gives_it() {
    let mut fake = moderator();
    open(&mut fake);
    fake.click("aside", "perms", ADA);
    let page = fake.slots["aside"].clone();
    let shown = words(&page);
    assert!(shown.contains("All Granted Permissions") && shown.contains("Mod View · Ada L\\."), "{shown}");
    let tree = page.to_string();
    // Kick comes from Mods alone; Send Messages only from @everyone.
    assert!(tree.contains("Kick, Approve, and Reject Members") && tree.contains("Allows members to permanently ban"), "{tree}");
    assert!(tree.contains("Membership Permissions · Elevated · Moderator"), "{tree}");
    assert!(tree.contains("Send Messages and Create Posts") && tree.contains("@everyone"), "{tree}");
    assert!(tree.contains("1 Role") && tree.contains("\"id\":\"back\""), "{tree}");
    assert!(!tree.contains("Administrator"), "not an administrator: {tree}");

    fake.click("aside", "back", ADA);
    assert!(words(&fake.slots["aside"]).contains("Discord Join Date"), "Back returns to the panel");
    assert_eq!(fake.called_with("people.profile").len(), 1, "going back asks nothing again");
    fake.assert_clean();
}

#[test]
fn an_administrator_holds_every_permission_and_every_role_is_named_for_it() {
    let mut fake = fake_with(ADMIN, json!({ "id": ADA, "name": "Ada", "roles": ["50", "40"], "server": SERVER }))
        .answer("messages.search", |payload| search_answer(payload))
        .start();
    let shown = open(&mut fake);
    assert!(shown.contains("Administrator") && shown.contains("Create Events"), "every mod permission is listed: {shown}");
    fake.click("aside", "perms", ADA);
    let tree = fake.slots["aside"].to_string();
    assert!(tree.contains("Request to Speak") && tree.contains("Use Soundboard"), "{tree}");
    // Every role holding Administrator is named for each permission, highest first, @everyone last.
    assert!(tree.contains("Admin, Mods") && tree.contains("Admin, @everyone"), "{tree}");
    // 51 rows of permissions, each one list row.
    assert_eq!(tree.matches("\"kind\":\"item\"").count(), 51);
    fake.assert_clean();
}

#[test]
fn each_section_is_a_setting() {
    let mut fake = moderator();
    let full = open(&mut fake);
    for (key, heading) in [
        ("activity", "Server activity"),
        ("mod_permissions", "Mod permissions"),
        ("roles", "Roles"),
        ("account", "Account"),
    ] {
        fake.change(json!({ key: false }));
        fake.click("aside", "refresh", ADA);
        let shown = words(&fake.slots["aside"]);
        assert!(!caption(&fake.slots["aside"], heading), "{key} off: {shown}");
        assert!(shown.contains("Mod View") && shown.len() < full.len(), "{key}");
        fake.change(json!({ key: true }));
    }
    // Without All granted permissions the row and the page go, the chips stay.
    fake.change(json!({ "all_permissions": false }));
    fake.click("aside", "refresh", ADA);
    let shown = words(&fake.slots["aside"]);
    assert!(!shown.contains("All Granted Permissions") && shown.contains("Ban Members"), "{shown}");
    fake.change(json!({ "all_permissions": true, "date_format": "iso" }));
    fake.click("aside", "refresh", ADA);
    let shown = words(&fake.slots["aside"]);
    assert!(shown.contains("2025-07-30") && shown.contains("2025-09-15"), "{shown}");
    fake.change(json!({ "date_format": "mdy_long" }));
    fake.click("aside", "refresh", ADA);
    assert!(words(&fake.slots["aside"]).contains("July 30, 2025"));
    fake.assert_clean();
}

#[test]
fn without_server_activity_no_search_is_made() {
    let mut fake = fake_with(KICK, ada()).setting("activity", json!(false)).start();
    open(&mut fake);
    assert!(fake.called_with("messages.search").is_empty(), "the four searches are the setting's cost");
    assert!(!words(&fake.slots["aside"]).contains("Server activity"));
    fake.assert_clean();
}

#[test]
fn the_buttons_copy_open_the_profile_and_ask_again() {
    let mut fake = moderator();
    open(&mut fake);
    fake.click("aside", "copy_id", ADA);
    assert_eq!(fake.called_with("clipboard.write").last().unwrap()["text"], "175928847299117063");
    assert!(fake.toasts.last().unwrap().contains("Copied their ID"));
    fake.click("aside", "copy_mention", ADA);
    assert_eq!(fake.called_with("clipboard.write").last().unwrap()["text"], "<@175928847299117063>");

    fake.clear();
    fake.click("aside", "refresh", ADA);
    assert_eq!(fake.called_with("people.profile").len(), 1);
    assert_eq!(fake.called_with("messages.search").len(), 1, "a refresh asks Discord again, once");
    assert!(fake.slots.contains_key("aside"));

    fake.click("aside", "profile", ADA);
    assert_eq!(fake.last("ui.open_profile"), json!({ "person": ADA, "server": SERVER }));
    assert!(fake.slots.contains_key("aside"), "the panel stays beside the channel while the profile opens over the window");
    assert!(fake.called_with("messages.send").is_empty(), "it sends nothing, ever");
    fake.assert_clean();
}

#[test]
fn a_late_answer_for_a_panel_that_was_replaced_is_ignored() {
    let mut fake = fake_with(KICK, ada()).start();
    fake.click("menu.user", "open", ADA);
    fake.click("menu.user", "open", "discord:222222222222222222");
    assert_eq!(fake.waiting("messages.search").len(), 2, "each panel asked its first count");
    fake.finish("messages.search", ok(json!({ "total": 99, "hits": [], "indexing": false })));
    assert!(!fake.slots["aside"].to_string().contains("\"text\":\"99\""), "the old panel's answer is dropped");
    fake.assert_clean();
}

#[test]
fn a_person_without_the_permission_gets_a_word_not_a_panel() {
    // "Only where you can moderate" is on and the account can't: a stray click says why.
    let mut fake = fake_with(VIEW, ada()).start();
    assert!(!row_drawn(&fake));
    fake.click("menu.user", "open", ADA);
    assert!(fake.slots.get("aside").is_none());
    assert!(fake.toasts.last().is_some_and(|toast| toast.contains("needs a moderation permission")), "{:?}", fake.toasts);
    assert!(fake.called_with("people.profile").is_empty());
    fake.assert_clean();
}

#[test]
fn it_starts_with_no_settings_and_names_no_one_unasked() {
    // The host answers every call `true` here, which is no room and no servers: nothing is drawn but the page.
    let fake = Fake::new("mod-view-lite").start();
    assert!(!row_drawn(&fake), "no room, no row");
    assert!(fake.called_with("messages.send").is_empty() && fake.called_with("people.profile").is_empty() && fake.called_with("messages.search").is_empty());
    assert!(fake.toasts.is_empty() && fake.notices.is_empty());
    fake.assert_clean();
}

/// What the review's pictures draw: a timed-out, new account with moderation permissions, the panel and its second page.
#[test]
fn drawings_for_the_review() {
    let made = NOW - 3 * 86_400_000;
    let mut fake = fake_with(KICK | BAN, json!({ "id": ADA, "name": "Ada", "display_name": "Ada L.", "avatar": "https://cdn.discordapp.com/avatars/1/a.png",
            "roles": ["10", "40", "30"], "server": SERVER, "timed_out_until": NOW + 2 * 3_600_000 + 185_000 }))
        .answer("people.profile", move |_| {
            ok(json!({ "id": "175928847299117063", "name": "Ada", "username": "ada", "created_ms": made,
                       "joined_ms": NOW - 86_400_000, "role_names": ["Mods", "Helpers"], "mutual_servers": [] }))
        })
        .answer("messages.search", |payload| search_answer(payload))
        .start();
    fake.click("settings.page", "#opened", "");
    let shown = open(&mut fake);
    assert!(shown.contains("New account") && shown.contains("Timed Out") && shown.contains("Mods"), "{shown}");
    fake.keep_drawings("mod-view-lite");
    fake.click("aside", "perms", ADA);
    fake.keep_drawings("mod-view-lite-permissions");
    fake.assert_clean();
}


// ---- Moderating ----

const ME: &str = "1000";
const OWNER: &str = "999";
const MODS_BITS: u64 = KICK | BAN | MANAGE_ROLES | (1 << 40);

fn mod_roles() -> Value {
    json!([
        { "id": "50", "name": "Admin", "colour": 0xe74c3c, "position": 3, "permissions": ADMIN.to_string(), "managed": false },
        { "id": "40", "name": "Mods", "colour": 0x2ecc71, "position": 2, "permissions": (KICK | BAN | MANAGE_ROLES).to_string(), "managed": false },
        { "id": "30", "name": "Helpers", "position": 1, "permissions": "0", "managed": false },
        { "id": "20", "name": "Guests", "position": 1, "permissions": "0", "managed": false },
        { "id": "15", "name": "Booster", "position": 1, "permissions": "0", "managed": true },
        { "id": "10", "name": "@everyone", "position": 0, "permissions": (VIEW | SEND).to_string(), "managed": false }
    ])
}

/// The account (a Mod) moderating `target`'s roles, in a server `owner` owns.
fn moderating(bits: u64, target_roles: &[&str], owner: &str, timed_out: Option<u64>) -> ports_harness::Builder {
    let target = target_roles.iter().map(|r| r.to_string()).collect::<Vec<_>>();
    let owner = owner.to_owned();
    fake_with(bits, ada())
        .answer("account.me", |_| ok(json!({ "id": ME, "name": "Me" })))
        .answer("servers.details", move |_| {
            ok(json!({ "roles": mod_roles(), "emojis": [], "stickers": [], "permissions": bits.to_string(), "owner": owner }))
        })
        .answer("people.member", move |payload| {
            if payload["person"] == ME {
                ok(json!({ "id": ME, "name": "Me", "roles": ["10", "40"], "server": SERVER }))
            } else {
                let mut member = json!({ "id": ADA, "name": "Ada", "display_name": "Ada L.", "roles": target, "server": SERVER });
                if let Some(until) = timed_out {
                    member["timed_out_until"] = json!(until);
                }
                ok(member)
            }
        })
        .answer("messages.search", |payload| search_answer(payload))
}

fn ids(tree: &Value) -> String {
    tree.to_string()
}

fn panel(fake: &Fake) -> String {
    ids(&fake.slots["aside"])
}

#[test]
fn the_panel_is_beside_the_channel_and_its_buttons_follow_what_the_account_may_do() {
    let mut fake = moderating(MODS_BITS, &["10", "30"], OWNER, None).start();
    open(&mut fake);
    let tree = panel(&fake);
    // Kick, Ban, Timeout, six one-click times, an x on a role below theirs, an Add row for a free one.
    for id in ["profile", "kick", "ban", "timeout", "quick:0", "quick:5", "rm:30", "add:20"] {
        assert!(tree.contains(&format!("\"id\":\"{id}\"")), "{id}: {tree}");
    }
    for words in ["60s", "5m", "10m", "1h", "1d", "1w", "Time out for", "Add Guests"] {
        assert!(tree.contains(words), "{words}: {tree}");
    }
    // Not above the account's rank, not managed: Admin and Mods can't be given, nor Booster.
    assert!(!tree.contains("add:50") && !tree.contains("add:40") && !tree.contains("add:15"), "{tree}");
    assert!(fake.slots.get("dialog").is_none(), "no dialog until a button");
    assert!(fake.api.moderated.is_empty(), "opening acts on nobody");
    fake.assert_clean();

    // Without Ban and Time Out Members, there are no such buttons; without Manage Roles, no role edits.
    let mut fake = moderating(KICK, &["10", "30"], OWNER, None).start();
    open(&mut fake);
    let tree = panel(&fake);
    assert!(tree.contains("\"id\":\"kick\"") && !tree.contains("\"id\":\"ban\"") && !tree.contains("\"id\":\"timeout\"") && !tree.contains("rm:30"), "{tree}");
    fake.assert_clean();

    // Someone at or above the account's rank: nothing to do to them.
    let mut fake = moderating(MODS_BITS, &["10", "40"], OWNER, None).start();
    open(&mut fake);
    let tree = panel(&fake);
    assert!(!tree.contains("\"id\":\"kick\"") && !tree.contains("\"id\":\"ban\"") && !tree.contains("\"id\":\"timeout\"") && !tree.contains("rm:"), "{tree}");
    assert!(tree.contains("\"id\":\"profile\""), "their profile is still one click away");
    fake.assert_clean();

    // The Moderation buttons setting turns every act off; the panel only reads.
    let mut fake = moderating(MODS_BITS, &["10", "30"], OWNER, None).setting("actions", json!(false)).start();
    open(&mut fake);
    let tree = panel(&fake);
    for id in ["kick", "ban", "timeout", "quick:0", "rm:30", "add:20"] {
        assert!(!tree.contains(&format!("\"id\":\"{id}\"")), "{id}: {tree}");
    }
    fake.assert_clean();
}

#[test]
fn kick_asks_first_then_calls_discord_with_the_reason_and_closes_the_panel() {
    let mut fake = moderating(MODS_BITS, &["10", "30"], OWNER, None).start();
    open(&mut fake);
    fake.click("aside", "kick", ADA);
    let dialog = fake.slots["dialog"].clone();
    let shown = words(&dialog);
    assert!(shown.contains("Kick Ada L.?") && shown.contains("can join again with a new invite. The reason goes in the server's audit log."), "{shown}");
    let tree = dialog.to_string();
    assert!(tree.contains("Reason (optional)") && tree.contains("\"id\":\"confirm\"") && tree.contains("\"id\":\"cancel\"") && tree.contains("\"variant\":\"danger\""), "{tree}");
    assert!(fake.api.moderated.is_empty(), "the dialog acts on nobody");

    // Cancel does nothing.
    fake.click("dialog", "cancel", ADA);
    assert!(fake.slots.get("dialog").is_none() && fake.api.moderated.is_empty());

    fake.click("aside", "kick", ADA);
    fake.set_widget("dialog", "reason", "spam links", ADA);
    assert!(fake.api.moderated.is_empty());
    fake.click("dialog", "confirm", ADA);
    assert!(fake.slots.get("dialog").is_none(), "the dialog goes on confirm");
    assert_eq!(fake.api.moderated, [json!({ "server": SERVER, "person": "175928847299117063", "action": "kick", "reason": "spam links" })]);
    // Discord answers later; then the person is told and the panel, about someone no longer there, goes.
    assert!(fake.toasts.is_empty(), "nothing is claimed before Discord answers");
    fake.finish("discord.moderate", ok(json!(true)));
    assert!(fake.toasts.last().is_some_and(|toast| toast.contains("Kicked Ada L.")), "{:?}", fake.toasts);
    assert!(fake.slots.get("aside").is_none(), "the panel closes after a kick");
    fake.assert_clean();
}

#[test]
fn ban_offers_discords_message_history_and_defaults_to_deleting_none() {
    let mut fake = moderating(MODS_BITS, &["10", "30"], OWNER, None).start();
    open(&mut fake);
    fake.click("aside", "ban", ADA);
    let tree = fake.slots["dialog"].to_string();
    for want in ["Ban Ada L.?", "can't join again until unbanned", "DELETE THEIR MESSAGES FROM", "Don't delete any", "The last hour", "The last 6 hours", "The last 12 hours", "The last 24 hours", "The last 3 days", "The last 7 days", "Reason (optional)"] {
        assert!(tree.contains(want), "{want}: {tree}");
    }
    fake.click("dialog", "confirm", ADA);
    assert_eq!(fake.api.moderated, [json!({ "server": SERVER, "person": "175928847299117063", "action": "ban", "delete_seconds": 0 })]);
    fake.finish("discord.moderate", ok(json!(true)));
    assert!(fake.toasts.last().is_some_and(|toast| toast.contains("Banned Ada L.")));
    assert!(fake.slots.get("aside").is_none());

    let mut fake = moderating(MODS_BITS, &["10", "30"], OWNER, None).start();
    open(&mut fake);
    fake.click("aside", "ban", ADA);
    fake.set_widget("dialog", "choice", "The last 3 days", ADA);
    fake.set_widget("dialog", "reason", "raid", ADA);
    fake.click("dialog", "confirm", ADA);
    assert_eq!(fake.api.moderated, [json!({ "server": SERVER, "person": "175928847299117063", "action": "ban", "delete_seconds": 259_200, "reason": "raid" })]);
    fake.assert_clean();
}

#[test]
fn timeout_asks_for_a_duration_and_the_panel_counts_it_down_once_discord_agrees() {
    let mut fake = moderating(MODS_BITS, &["10", "30"], OWNER, None).start();
    open(&mut fake);
    fake.click("aside", "timeout", ADA);
    let tree = fake.slots["dialog"].to_string();
    for want in ["Time out Ada L.", "can read the server but can't send messages, react, or join voice", "DURATION", "60 seconds", "5 minutes", "10 minutes", "1 hour", "1 day", "1 week"] {
        assert!(tree.contains(want), "{want}: {tree}");
    }
    fake.set_widget("dialog", "choice", "1 week", ADA);
    fake.set_widget("dialog", "reason", "cooling off", ADA);
    fake.click("dialog", "confirm", ADA);
    assert_eq!(fake.api.moderated, [json!({ "server": SERVER, "person": "175928847299117063", "action": "timeout", "minutes": 10_080, "reason": "cooling off" })]);
    assert!(!words(&fake.slots["aside"]).contains("Timed Out"), "not before Discord says yes");
    fake.finish("discord.moderate", ok(json!(true)));
    let shown = words(&fake.slots["aside"]);
    assert!(shown.contains("Timed Out · 7d 0h 0m 0s") && shown.contains("Remove"), "{shown}");
    assert!(fake.toasts.last().is_some_and(|toast| toast.contains("Timed out Ada L. for 1 week")), "{:?}", fake.toasts);
    assert_eq!(fake.called_with("timers.every").len(), 1, "the countdown starts");
    assert!(fake.slots.contains_key("aside"));

    // Remove ends it, without a question.
    fake.click("aside", "end_timeout", ADA);
    assert_eq!(fake.api.moderated.last().unwrap(), &json!({ "server": SERVER, "person": "175928847299117063", "action": "end_timeout" }));
    fake.finish("discord.moderate", ok(json!(true)));
    let shown = words(&fake.slots["aside"]);
    assert!(!shown.contains("Timed Out") && shown.contains("Timeout"), "{shown}");
    assert_eq!(fake.called_with("timers.cancel").len(), 1);
    fake.assert_clean();
}

#[test]
fn a_timed_out_member_shows_remove_and_no_new_timeout() {
    let until = NOW + 600_000;
    let mut fake = moderating(MODS_BITS, &["10", "30"], OWNER, Some(until)).start();
    open(&mut fake);
    let tree = panel(&fake);
    assert!(tree.contains("Timed Out · 10m 0s left") && tree.contains("\"id\":\"end_timeout\""), "{tree}");
    assert!(!tree.contains("\"id\":\"timeout\"") && !tree.contains("quick:0"), "{tree}");
    fake.assert_clean();
}

#[test]
fn the_quick_timeouts_act_at_once_for_each_time() {
    let mut fake = moderating(MODS_BITS, &["10", "30"], OWNER, None).start();
    open(&mut fake);
    for (at, minutes) in [(0, 1), (1, 5), (2, 10), (3, 60), (4, 1440), (5, 10_080)] {
        fake.click("aside", &format!("quick:{at}"), ADA);
        assert!(fake.slots.get("dialog").is_none(), "one click, no question");
        assert_eq!(fake.api.moderated.last().unwrap(), &json!({ "server": SERVER, "person": "175928847299117063", "action": "timeout", "minutes": minutes }));
        // Refused each time here: the panel keeps asking for the next.
        fake.finish("discord.moderate", json!({ "error": { "message": "Missing Permissions" } }));
    }
    assert_eq!(fake.api.moderated.len(), 6);
    fake.assert_clean();

    // The setting takes the buttons away.
    let mut fake = moderating(MODS_BITS, &["10", "30"], OWNER, None).setting("quick_timeouts", json!(false)).start();
    open(&mut fake);
    let tree = panel(&fake);
    assert!(tree.contains("\"id\":\"timeout\"") && !tree.contains("quick:0") && !tree.contains("Time out for"), "{tree}");
    fake.assert_clean();
}

#[test]
fn a_refusal_is_discords_own_sentence_and_changes_nothing() {
    let mut fake = moderating(MODS_BITS, &["10", "30"], OWNER, None).start();
    open(&mut fake);
    let before = panel(&fake);
    fake.click("aside", "quick:2", ADA);
    fake.finish("discord.moderate", json!({ "error": { "message": "Missing Permissions" } }));
    assert!(fake.toasts.last().is_some_and(|toast| toast.contains("Missing Permissions")), "{:?}", fake.toasts);
    assert_eq!(panel(&fake), before, "nothing was done, nothing is shown as done");
    fake.assert_clean();
}

#[test]
fn roles_are_taken_and_given_at_once_and_shown_as_changed_when_discord_agrees() {
    let mut fake = moderating(MODS_BITS, &["10", "30"], OWNER, None).start();
    open(&mut fake);
    fake.click("aside", "rm:30", ADA);
    assert!(fake.slots.get("dialog").is_none());
    assert_eq!(fake.api.moderated.last().unwrap(), &json!({ "server": SERVER, "person": "175928847299117063", "action": "remove_role", "role": "30" }));
    fake.finish("discord.moderate", ok(json!(true)));
    let tree = panel(&fake);
    assert!(!tree.contains("rm:30") && tree.contains("add:30") && tree.contains("No Roles"), "{tree}");
    assert!(fake.toasts.last().is_some_and(|toast| toast.contains("Took Helpers from Ada L.")), "{:?}", fake.toasts);

    fake.click("aside", "add:20", ADA);
    assert_eq!(fake.api.moderated.last().unwrap(), &json!({ "server": SERVER, "person": "175928847299117063", "action": "add_role", "role": "20" }));
    fake.finish("discord.moderate", ok(json!(true)));
    let tree = panel(&fake);
    assert!(tree.contains("rm:20") && !tree.contains("add:20"), "{tree}");
    assert!(fake.toasts.last().is_some_and(|toast| toast.contains("Gave Ada L. Guests")), "{:?}", fake.toasts);
    fake.assert_clean();

    // Role edits are their own setting.
    let mut fake = moderating(MODS_BITS, &["10", "30"], OWNER, None).setting("role_edits", json!(false)).start();
    open(&mut fake);
    let tree = panel(&fake);
    assert!(!tree.contains("rm:") && !tree.contains("add:") && tree.contains("Helpers") && tree.contains("\"id\":\"kick\""), "{tree}");
    fake.assert_clean();
}

#[test]
fn the_owner_wears_a_crown_holds_everything_and_cannot_be_moderated() {
    let mut fake = moderating(MODS_BITS, &["10"], ADA.trim_start_matches("discord:"), None).start();
    open(&mut fake);
    let tree = panel(&fake);
    assert!(tree.contains("Server Owner") && tree.contains("\"icon\":\"crown\""), "{tree}");
    assert!(tree.contains("Administrator") && tree.contains("Ban Members"), "every mod permission, from owning the server: {tree}");
    for id in ["kick", "ban", "timeout", "quick:0", "rm:", "add:"] {
        assert!(!tree.contains(&format!("\"id\":\"{id}")), "{id}: {tree}");
    }
    fake.click("aside", "perms", ADA);
    let page = panel(&fake);
    assert!(page.contains("Server Owner") && page.matches("\"kind\":\"item\"").count() >= 51, "{page}");
    fake.assert_clean();
}

#[test]
fn the_server_owner_account_may_moderate_anyone_below_the_owner() {
    // The account owns the server: ranks don't matter, and its own roles are not needed.
    let mut fake = moderating(ADMIN, &["10", "40", "50"], ME, None)
        .answer("people.member", |payload| {
            if payload["person"] == ME { ok(Value::Null) } else { ok(json!({ "id": ADA, "name": "Ada", "roles": ["10", "50"], "server": SERVER })) }
        })
        .start();
    open(&mut fake);
    let tree = panel(&fake);
    assert!(tree.contains("\"id\":\"kick\"") && tree.contains("\"id\":\"ban\"") && tree.contains("rm:50"), "{tree}");
    // An administrator can't be timed out.
    assert!(!tree.contains("\"id\":\"timeout\""), "{tree}");
    fake.assert_clean();
}

#[test]
fn a_channels_overwrites_are_on_the_permissions_page_and_cost_one_local_read() {
    let mut fake = moderating(MODS_BITS, &["10", "30"], OWNER, None)
        .room_overwrites(
            vec![json!({ "id": SERVER, "kind": "role", "allow": "0", "deny": SEND.to_string() }), json!({ "id": "30", "kind": "role", "allow": (1u64 << 38).to_string(), "deny": "0" })],
            "0",
            false,
        )
        .start();
    open(&mut fake);
    assert!(fake.called_with("rooms.overwrites").is_empty(), "nothing is read until the page opens");
    fake.click("aside", "perms", ADA);
    assert_eq!(fake.called_with("rooms.overwrites"), [json!({ "room": ROOM })]);
    let shown = words(&fake.slots["aside"]);
    assert!(shown.contains("In #general") && shown.contains("Denied here") && shown.contains("Allowed here") && shown.contains("In the server"), "{shown}");
    assert!(shown.contains("Send Messages and Create Posts"), "{shown}");
    fake.click("aside", "back", ADA);
    fake.change(json!({ "channel_access": false }));
    fake.clear();
    fake.click("aside", "perms", ADA);
    assert!(fake.called_with("rooms.overwrites").is_empty() && !words(&fake.slots["aside"]).contains("In #general"));
    fake.assert_clean();
}

#[test]
fn closing_the_panel_or_leaving_the_server_takes_a_dialog_with_it() {
    let mut fake = moderating(MODS_BITS, &["10", "30"], OWNER, None).start();
    open(&mut fake);
    fake.click("aside", "ban", ADA);
    assert!(fake.slots.contains_key("dialog"));
    fake.input(json!({ "kind": "dismissed", "slot": "aside" }));
    assert!(fake.slots.get("dialog").is_none(), "a confirmation for a closed panel can't be pressed");
    fake.assert_clean();
}
