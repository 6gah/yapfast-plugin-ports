//! Show Hidden Things in the helper: a timed-out member of the open member list gets a clock on their
//! messages (Yapfast's member list already draws its own for everyone; not where the account may time them out, unless asked), and a server
//! with paused or switched-off invites says so on its tile.
use ports_harness::{Fake, ok};
use serde_json::{Value, json};

/// 2026-01-01 00:00 UTC, the harness's clock.
const NOW: u64 = 1_767_225_600_000;
const HOUR: u64 = 3_600_000;
const ADA: &str = "500000000000000005";
const BOB: &str = "600000000000000006";
const A: &str = "1500000000000000100";
const B: &str = "1500000000000000200";
const MODERATE_MEMBERS: u64 = 1 << 40;

fn details(server: &str) -> Value {
    match server {
        A => json!({ "invites_paused_until": NOW + 2 * HOUR + 13 * 60_000, "age_restricted": true, "mfa": true, "permissions": "0" }),
        B => json!({ "invites_disabled": true, "permissions": MODERATE_MEMBERS.to_string() }),
        _ => json!({ "permissions": "0" }),
    }
}

fn fake() -> ports_harness::Builder {
    Fake::new("show-hidden-things")
        .answer("servers.list", |_| ok(json!([{ "id": A, "name": "Rustaceans", "muted": false, "permissions": "0" }, { "id": B, "name": "Lovelace", "muted": false, "permissions": MODERATE_MEMBERS.to_string() }])))
        .answer("servers.details", |p| {
            let mut answer = details(p["server"].as_str().unwrap_or_default());
            answer["roles"] = json!([]);
            answer["emojis"] = json!([]);
            answer["stickers"] = json!([]);
            ok(answer)
        })
        .answer("app.locale", |_| ok(json!({ "locale": "en-GB", "utc_offset_minutes": 0 })))
        .answer("people.members", |_| {
            ok(json!([
                { "id": ADA, "name": "ada", "roles": [], "timed_out_until": NOW + 2 * HOUR },
                { "id": BOB, "name": "bob", "roles": [] }
            ]))
        })
}

fn open(fake: &mut Fake, server: &str) {
    fake.event("room_selected", Some(&format!("discord:{server}:2")), None, false, json!({ "server": server, "name": "general", "network": "discord" }));
}

#[test]
fn a_timeout_shows_a_clock_to_everyone() {
    let mut fake = fake().start();
    let badge = fake.decorate("discord:1:2", "d:1", ADA, "hi", false);
    assert_eq!(badge["author"][0]["icon"], "clock");
    assert_eq!(badge["author"][0]["tone"], "warning");
    assert_eq!(badge["author"][0]["tooltip"], "Timed out until 02:00");
    assert!(badge["author"][0].get("text").is_none_or(|t| t.as_str().is_none_or(str::is_empty)), "the clock alone");
    assert!(fake.decorate("discord:1:2", "d:2", BOB, "hi", false).is_null(), "not timed out");

    fake.change(json!({ "timeout_words": "words" }));
    let badge = fake.decorate("discord:1:2", "d:3", ADA, "hi", false);
    assert_eq!((badge["author"][0]["text"].as_str(), badge["author"][0]["icon"].as_str()), (Some("Timed out"), Some("clock")));

    fake.change(json!({ "show_timeouts": false }));
    assert!(fake.decorate("discord:1:2", "d:4", ADA, "hi", false).is_null(), "messages off");

    // The page: two sections over the manifest's forms, then the server picker.
    fake.input(json!({ "kind": "widget", "slot": "settings.page", "id": "#opened", "value": "", "subject": "" }));
    let page = ports_harness::words(&fake.slots["settings.page"]);
    assert!(page.contains("Timeouts") && page.contains("Server tiles") && page.contains("Servers"), "{page}");
    fake.keep_drawings("show-hidden-things");
    fake.assert_clean();
}

#[test]
fn a_ticking_minute_reads_the_list_again_and_an_end_takes_the_clock_away() {
    let mut fake = fake().start();
    fake.clear();
    fake.tick("tick");
    assert_eq!(fake.called_with("people.members").len(), 1);
    assert!(fake.called_with("ui.redecorate").is_empty(), "nothing changed: the rows are not drawn again");
    fake.assert_clean();
}

#[test]
fn where_the_account_may_time_out_yapfast_draws_its_own_clock() {
    let mut fake = fake().start();
    // Known from the server list alone, before any details are read.
    assert!(fake.decorate(&format!("discord:{B}:2"), "d:0", ADA, "hi", false).is_null());
    open(&mut fake, B);
    // Server B gave this account Moderate Members.
    assert!(fake.decorate(&format!("discord:{B}:2"), "d:1", ADA, "hi", false).is_null());
    assert!(!fake.decorate("discord:1:2", "d:2", ADA, "hi", false).is_null(), "another server shows it");
    fake.change(json!({ "timeouts_for_moderators": true }));
    assert!(!fake.decorate(&format!("discord:{B}:2"), "d:3", ADA, "hi", false).is_null());
    fake.assert_clean();
}

#[test]
fn a_tile_says_the_invites_are_paused_or_off() {
    let mut fake = fake().start();
    fake.tick("pump");
    assert_eq!(fake.called_with("servers.details").len(), 2);
    let tip = fake.place("server", A).expect("a tile mark").clone();
    assert_eq!(tip["tooltip"], "Invites paused until 02:13");
    assert!(tip.get("badges").is_none(), "no pill unless asked");
    assert_eq!(fake.place("server", B).unwrap()["tooltip"], "Invites are off");

    fake.change(json!({ "rail_badge": true, "show_age_restricted": true, "show_mfa": true, "paused_format": "left" }));
    fake.tick("pump");
    let tip = fake.place("server", A).unwrap();
    assert_eq!(tip["tooltip"], "Invites paused, 2h 13m left\nAge-restricted\nTwo-factor authentication needed for moderators");
    assert_eq!(tip["badges"][0], json!({ "text": "Paused", "tone": "warning" }));
    assert_eq!(fake.place("server", B).unwrap()["badges"][0], json!({ "text": "Off", "tone": "danger" }));

    fake.change(json!({ "show_invites_paused": false }));
    assert_eq!(fake.place("server", A).unwrap()["tooltip"], "Age-restricted\nTwo-factor authentication needed for moderators");
    assert!(fake.place("server", B).is_none(), "nothing to say about B any more");
    fake.change(json!({ "show_age_restricted": false, "show_mfa": false }));
    assert!(fake.places.is_empty(), "{:?}", fake.places);
    fake.assert_clean();
}

#[test]
fn a_pause_that_ended_comes_off_its_tile_and_the_open_server_is_read_again() {
    use std::cell::Cell;
    use std::rc::Rc;
    let until = Rc::new(Cell::new(NOW + 3 * 60_000));
    let seen = until.clone();
    let mut fake = Fake::new("show-hidden-things")
        .answer("servers.list", |_| ok(json!([{ "id": A, "name": "Rustaceans", "muted": false }])))
        .answer("servers.details", move |_| ok(json!({ "invites_paused_until": seen.get(), "permissions": "0", "roles": [], "emojis": [], "stickers": [] })))
        .answer("app.locale", |_| ok(json!({ "locale": "en-GB", "utc_offset_minutes": 0 })))
        .answer("people.members", |_| ok(json!([])))
        .start();
    assert!(fake.place("server", A).is_some());
    // Opening the server reads it again (once, even when the room is announced twice).
    fake.clock_ms = NOW + 60_000;
    fake.clear();
    open(&mut fake, A);
    open(&mut fake, A);
    assert_eq!(fake.called_with("servers.details").len(), 1);
    assert_eq!(fake.place("server", A).unwrap()["tooltip"], "Invites paused until 00:03");
    fake.clock_ms = NOW + 4 * 60_000;
    fake.tick("tiles");
    assert!(fake.place("server", A).is_none(), "the pause is over: the tile is quiet");
    until.set(NOW + 2 * HOUR);
    fake.clock_ms = NOW + 5 * 60_000;
    open(&mut fake, A);
    assert_eq!(fake.place("server", A).unwrap()["tooltip"], "Invites paused until 02:00", "read again on open");
    fake.assert_clean();
}

#[test]
fn a_server_it_cannot_read_has_no_tile_and_starts_quietly() {
    let mut fake = Fake::new("show-hidden-things")
        .answer("servers.list", |_| ok(json!([{ "id": A, "name": "Rustaceans", "muted": false }])))
        .answer("servers.details", |_| ports_harness::denied("not in that server"))
        .start();
    assert!(fake.places.is_empty());
    fake.assert_clean();
}

#[test]
fn only_a_tile_setting_reads_the_servers_again() {
    let mut fake = fake().start();
    fake.tick("pump");
    fake.clear();
    fake.change(json!({ "timeout_words": "words" }));
    fake.tick("pump");
    assert!(fake.called_with("servers.details").is_empty(), "a clock setting needs no server read");
    fake.change(json!({ "show_mfa": true }));
    fake.tick("pump");
    assert_eq!(fake.called_with("servers.details").len(), 2, "a tile setting reads each server once");
    fake.assert_clean();
}
