//! Server Info in the helper: a "Server Info" row in the server's menu and its
//! header menu opens a dialog of the server's facts (servers.details); the
//! rail tooltip option puts some of them on the server's tile.
use ports_harness::{Fake, ok, words};
use serde_json::{Value, json};

const ICON: &str = "https://cdn.discordapp.com/icons/10/abc.png";
const BANNER: &str = "https://cdn.discordapp.com/banners/10/ban.png";

fn details() -> Value {
    json!({
        "owner": "175928847299117063", "created_ms": 1_709_424_000_000u64, "joined_ms": 1_600_000_000_000u64,
        "member_count": 12_345, "banner": BANNER, "boosts": 14, "boost_tier": 2, "verified": true, "community": true,
        "invites_disabled": false, "age_restricted": false, "mfa": true,
        "text_channels": 5, "voice_channels": 3, "categories": 2, "role_count": 9
    })
}

fn fake() -> ports_harness::Builder {
    Fake::new("server-info")
        .server_details(details())
        .answer("servers.list", |_| ok(json!([{ "id": "1500000000000000100", "name": "Rustaceans", "icon": ICON, "muted": false }, { "id": "1500000000000000200", "name": "Lovelace Fans", "muted": false }])))
        .answer("people.get", |_| ok(json!({ "id": "175928847299117063", "name": "ada", "display_name": "Ada" })))
        .answer("app.locale", |_| ok(json!({ "locale": "en-GB", "utc_offset_minutes": 0 })))
}

#[test]
fn starts_with_no_settings_and_reads_nothing() {
    let fake = Fake::new("server-info").start();
    assert!(fake.called_with("servers.details").is_empty());
    assert!(fake.places.is_empty(), "no tooltip until asked for");
    fake.assert_clean();
}

#[test]
fn both_menus_open_the_dialog_with_every_fact() {
    let mut fake = fake().start();
    fake.input(json!({ "kind": "widget", "slot": "settings.page", "id": "#opened", "value": "", "subject": "" }));
    assert!(fake.slots.contains_key("settings.page"));
    for target in ["server", "server_header"] {
        fake.menu("info", "discord:1500000000000000100");
        let tree = fake.slots["dialog"].clone();
        let shown = words(&tree);
        for want in [
            "Rustaceans", "Server owner", "Ada", "Created", "03/03/2024", "Joined", "13/09/2020", "14 boosts, level 2", "12,345",
            "5 text, 3 voice, 2 categories", "Roles", "Verified", "Community", "Two-factor for moderators",
        ] {
            assert!(shown.contains(want), "{target}: missing {want}: {shown}");
        }
        let json = tree.to_string();
        assert!(json.contains("icons/10/abc.png?size=128") && json.contains("banners/10/ban.png?size=1024"), "{json}");
        assert!(!shown.contains("discord:"), "{shown}");
    }
    assert_eq!(fake.last("servers.details")["server"], "1500000000000000100", "the bare id");
    fake.keep_drawings("server-info");
    fake.assert_clean();
}

#[test]
fn the_owner_link_opens_their_profile() {
    let mut fake = fake().start();
    fake.menu("info", "discord:1500000000000000100");
    fake.click("dialog", "owner", "");
    let opened = fake.called_with("ui.open_profile");
    assert_eq!(opened.len(), 1, "{:?}", fake.methods());
    assert_eq!(opened[0]["person"], "175928847299117063");
    fake.assert_clean();
}

#[test]
fn every_item_and_look_setting_changes_the_dialog() {
    let mut fake = fake().start();
    fake.menu("info", "discord:1500000000000000100");
    let off = [
        ("owner", "Server owner"), ("creation_date", "Created"), ("join_date", "Joined"), ("boosts", "Server boosts"),
        ("members", "Members"), ("channels", "Channels"), ("roles", "Roles"), ("features", "Verified"),
    ];
    for (key, word) in off {
        assert!(words(&fake.slots["dialog"]).contains(word), "{key}");
        fake.change(json!({ key: false }));
        assert!(!words(&fake.slots["dialog"]).contains(word), "{key} off hides {word}: {}", words(&fake.slots["dialog"]));
        fake.change(json!({ key: true }));
    }
    fake.change(json!({ "show_banner": false, "show_icon": false }));
    let json = fake.slots["dialog"].to_string();
    assert!(!json.contains("banners") && !json.contains("icons/10"), "{json}");
    assert!(words(&fake.slots["dialog"]).contains("Rustaceans"), "the name stays");
    fake.change(json!({ "date_format": "dmy" }));
    assert!(words(&fake.slots["dialog"]).contains("3 Mar 2024"), "{}", words(&fake.slots["dialog"]));
    fake.change(json!({ "date_format": "mdy", "show_time": true }));
    assert!(words(&fake.slots["dialog"]).contains("Mar 3, 2024 00:00"), "{}", words(&fake.slots["dialog"]));
    fake.change(json!({ "date_format": "iso", "show_time": false }));
    assert!(words(&fake.slots["dialog"]).contains("2024-03-03"));
    fake.assert_clean();
}

#[test]
fn the_dates_follow_the_computers_offset() {
    let mut fake = fake()
        .answer("app.locale", |_| ok(json!({ "locale": "en-GB", "utc_offset_minutes": -60 })))
        .start();
    fake.menu("info", "1500000000000000100");
    assert!(words(&fake.slots["dialog"]).contains("02/03/2024"), "{}", words(&fake.slots["dialog"]));
}

#[test]
fn a_server_never_opened_has_no_member_count_and_a_failed_read_is_said() {
    let mut fake = Fake::new("server-info")
        .server_details(json!({ "created_ms": 1_709_424_000_000u64, "boosts": 0, "boost_tier": 0, "text_channels": 1, "voice_channels": 0, "categories": 0, "role_count": 1 }))
        .answer("servers.list", |_| ok(json!([])))
        .answer("app.locale", |_| ok(json!({ "locale": "en-GB", "utc_offset_minutes": 0 })))
        .start();
    fake.menu("info", "discord:1500000000000000999");
    let shown = words(&fake.slots["dialog"]);
    assert!(shown.contains("Server 1500000000000000999") && shown.contains("Members") && shown.contains("-"), "{shown}");
    assert!(shown.contains("0 boosts, level 0") && shown.contains("None"), "{shown}");
    let mut bad = Fake::new("server-info").answer("servers.details", |_| ports_harness::denied("not in that server")).start();
    bad.menu("info", "1500000000000000005");
    assert!(words(&bad.slots["dialog"]).contains("Couldn't read this server: not in that server"));
    bad.assert_clean();
    fake.assert_clean();
}

#[test]
fn a_late_answer_fills_the_open_dialog() {
    let mut fake = Fake::new("server-info")
        .answer("servers.details", |p| ports_harness::pending(&p.to_string()))
        .start();
    fake.menu("info", "1500000000000000100");
    assert!(words(&fake.slots["dialog"]).contains("Reading the server"));
    fake.finish("servers.details", ok(details()));
    assert!(words(&fake.slots["dialog"]).contains("14 boosts, level 2"));
    fake.input(json!({ "kind": "dismissed", "slot": "dialog" }));
    fake.assert_clean();
}

#[test]
fn the_rail_tooltip_lists_the_chosen_facts_and_goes_when_off() {
    let a = "1500000000000000100".to_owned();
    let mut fake = fake().setting("rail_tooltip", json!(true)).start();
    fake.tick("pump");
    for id in ["1500000000000000100", "1500000000000000200"] {
        let mark = fake.place("server", id).unwrap_or_else(|| panic!("a tooltip on {id}: {:?}", fake.places));
        let tip = mark["tooltip"].as_str().unwrap();
        assert_eq!(tip, "Created: 03/03/2024\nBoosts: 14 boosts, level 2\nMembers: 12,345", "{tip}");
    }
    fake.change(json!({ "tip_owner": true, "tip_channels": true }));
    let tip = fake.place("server", &a).unwrap()["tooltip"].as_str().unwrap().to_owned();
    assert_eq!(tip, "Owner: Ada\nCreated: 03/03/2024\nBoosts: 14 boosts, level 2\nMembers: 12,345", "four lines at most: the fifth fact (Channels) is cut by Yapfast's limit: {tip}");
    fake.change(json!({ "tip_boosts": false }));
    let tip = fake.place("server", &a).unwrap()["tooltip"].as_str().unwrap().to_owned();
    assert!(tip.ends_with("Channels: 8"), "{tip}");
    fake.change(json!({ "tip_creation_date": false, "tip_boosts": false, "tip_members": false, "tip_owner": false, "tip_channels": false }));
    assert!(fake.place("server", &a).is_none(), "nothing to say, no mark");
    fake.change(json!({ "tip_members": true }));
    assert_eq!(fake.place("server", &a).unwrap()["tooltip"], "Members: 12,345");
    fake.change(json!({ "rail_tooltip": false }));
    assert!(fake.places.is_empty(), "{:?}", fake.places);
    fake.assert_clean();
}

#[test]
fn a_big_list_is_read_five_at_a_time() {
    let ids: Vec<Value> = (1..=12u64).map(|n| json!({ "id": (1_500_000_000_000_000_000u64 + n).to_string(), "name": format!("S{n}"), "muted": false })).collect();
    let mut fake = Fake::new("server-info")
        .setting("rail_tooltip", json!(true))
        .server_details(details())
        .answer("servers.list", move |_| ok(json!(ids)))
        .start();
    assert_eq!(fake.called_with("servers.details").len(), 5);
    fake.tick("pump");
    assert_eq!(fake.called_with("servers.details").len(), 10);
    fake.tick("pump");
    assert_eq!(fake.called_with("servers.details").len(), 12);
    assert_eq!(fake.places.len(), 12);
    fake.assert_clean();
}

#[test]
fn an_owner_people_get_cannot_name_falls_back_to_the_profile() {
    let mut fake = fake()
        .answer("people.get", |_| ports_harness::denied("not known"))
        .answer("people.profile", |_| ok(json!({ "id": "175928847299117063", "name": "Grace" })))
        .start();
    fake.menu("info", "1500000000000000100");
    assert!(words(&fake.slots["dialog"]).contains("Grace"), "{}", words(&fake.slots["dialog"]));
    assert_eq!(fake.last("people.profile")["server"], "1500000000000000100");
    fake.input(json!({ "kind": "dismissed", "slot": "dialog" }));
    fake.assert_clean();
}

#[test]
fn no_owner_lookups_while_both_owner_lines_are_off() {
    let mut fake = fake().setting("owner", json!(false)).setting("rail_tooltip", json!(true)).start();
    fake.tick("pump");
    assert!(fake.called_with("people.get").is_empty() && fake.called_with("people.profile").is_empty());
    fake.assert_clean();
}
