//! member-count in the helper: the server tile gets a tooltip of the counts (total from servers.details asked by the BARE id,
//! online counted from the open member list, voice from rooms.list), a menu row opens a dialog, settings change both.
use ports_harness::{Fake, ok};
use serde_json::{Value, json};

const SERVER: &str = "1500000000000000100";

fn start(settings: &[(&str, Value)]) -> Fake {
    let mut builder = Fake::new("member-count")
        .answer("servers.list", |_| ok(json!([{ "id": "1500000000000000100", "name": "Hangout", "muted": false }])))
        .server_details(json!({ "member_count": 12_345, "created_ms": 1_709_424_000_000u64, "boosts": 1, "boost_tier": 0,
            "text_channels": 1, "voice_channels": 1, "categories": 1, "role_count": 1 }))
        .answer("people.members", |_| ok(json!([
            { "person": "1", "server": SERVER, "roles": [], "presence": "online" },
            { "person": "2", "server": SERVER, "roles": [], "presence": "idle" },
            { "person": "3", "server": SERVER, "roles": [], "presence": "dnd" },
            { "person": "4", "server": SERVER, "roles": [], "presence": "offline" },
        ])))
        .answer("rooms.list", |_| ok(json!([
            { "id": "discord:1500000000000000100:7", "name": "Lounge", "server": SERVER, "voice": [{ "id": "1", "name": "A" }, { "id": "2", "name": "B" }] },
            { "id": "discord:1500000000000000100:8", "name": "general", "server": SERVER },
            { "id": "discord:1500000000000000200:9", "name": "elsewhere", "server": "1500000000000000200", "voice": [{ "id": "3", "name": "C" }] },
        ])));
    for (key, value) in settings {
        builder = builder.setting(key, value.clone());
    }
    builder.start()
}

fn tooltip(fake: &Fake) -> String {
    fake.place("server", SERVER).map(|mark| mark["tooltip"].as_str().unwrap_or_default().to_owned()).unwrap_or_default()
}

fn settle(fake: &mut Fake) {
    for _ in 0..3 {
        fake.tick("pump");
    }
}

#[test]
fn the_tile_tooltip_says_online_and_members() {
    let mut fake = start(&[]);
    settle(&mut fake);
    let words = tooltip(&fake);
    assert_eq!(words, "3 online\n12,345 members", "{words}: idle and dnd count, offline does not");
    assert_eq!(fake.last("servers.details")["server"], SERVER, "asked by the bare id");
    fake.assert_clean();
}

#[test]
fn the_switches_change_what_counts() {
    let mut fake = start(&[("count_idle", json!(false)), ("count_dnd", json!(false)), ("tooltip_voice", json!(true))]);
    settle(&mut fake);
    let words = tooltip(&fake);
    assert!(words.starts_with("1 online") && words.contains("12,345 members") && words.contains("2 in voice"), "{words}");
    fake.change(json!({ "show_total": false, "number_style": "compact" }));
    assert!(!tooltip(&fake).contains("members"), "{}", tooltip(&fake));
    fake.assert_clean();
}

#[test]
fn the_rail_badge_follows_its_choice() {
    let mut fake = start(&[("rail_badge", json!("total")), ("number_style", json!("compact"))]);
    settle(&mut fake);
    let mark = fake.place("server", SERVER).cloned().expect("a mark");
    assert!(mark["badges"].to_string().contains("12K"), "{mark}");
    fake.change(json!({ "rail_badge": "off" }));
    let mark = fake.place("server", SERVER).cloned().expect("a mark");
    assert!(mark["badges"].as_array().is_none_or(Vec::is_empty), "{mark}");
    fake.assert_clean();
}

#[test]
fn the_menu_row_opens_a_dialog_of_the_counts() {
    let mut fake = start(&[]);
    fake.menu("count", "discord:1500000000000000100");
    let shown = ports_harness::words(&fake.slots["dialog"]);
    for want in ["Member count", "Hangout", "3", "online in this channel", "12,345", "total server members", "2", "members in voice"] {
        assert!(shown.contains(want), "missing {want}: {shown}");
    }
    assert!(!shown.contains("discord:"), "{shown}");
    fake.change(json!({ "voice_activity": false }));
    assert!(!ports_harness::words(&fake.slots["dialog"]).contains("in voice"));
    fake.keep_drawings("member-count");
    fake.assert_clean();
}
