//! Better Mutual Servers, function test with the real host's strictness:
//! `people.get` finds a BARE id only, `people.profile` takes the bare guild.
use ports_harness::real;
use ports_harness::{Fake, ok, words};
use serde_json::json;

fn fake() -> ports_harness::Builder {
    Fake::new("better-mutual-servers")
        .answer("people.get", |payload| {
            if payload["person"] == real::ALICE {
                ok(json!({ "id": real::ALICE, "name": "alice", "display_name": "Alice" }))
            } else {
                ports_harness::denied("no such person")
            }
        })
        .answer("app.locale", |_| ok(json!({ "locale": "en-GB", "utc_offset_minutes": 0 })))
        .answer("servers.list", |_| ok(json!([{ "id": real::GUILD, "name": "Rustaceans", "muted": false }])))
        .answer("servers.details", |_| ok(json!({ "roles": [], "emojis": [], "stickers": [] })))
        .answer("people.profile", |payload| match payload["server"].as_str() {
            None => ok(json!({ "id": real::ALICE, "name": "Alice", "username": "alice", "created_ms": 0,
                "mutual_servers": [{ "id": real::GUILD, "nick": "countess" }] })),
            Some(server) if server == real::GUILD => ok(json!({ "id": real::ALICE, "name": "Alice", "username": "alice", "created_ms": 0,
                "joined_ms": 1_709_424_000_000u64, "role_names": ["Admin"] })),
            Some(_) => ports_harness::denied("not a bare guild"),
        })
}

#[test]
fn the_menu_target_in_either_shape_names_the_person_and_asks_with_the_bare_guild() {
    for target in [real::ALICE.to_owned(), real::person_id(real::ALICE)] {
        let mut fake = fake().start();
        fake.menu("mutual", &target);
        let shown = words(&fake.slots["dialog"]);
        assert!(shown.contains("Mutual Servers with Alice"), "{target}: {shown}");
        assert!(shown.contains("Rustaceans") && shown.contains("Joined 3 Mar 2024") && shown.contains("Admin"), "{shown}");
        assert!(!shown.contains("discord:") && !shown.contains("Server 1300"), "{shown}");
        for call in fake.called_with("people.profile") {
            assert!(!call["person"].as_str().unwrap().contains("discord:"), "{call}");
        }
        assert_eq!(fake.called_with("people.profile")[1]["server"], real::GUILD);
        fake.assert_clean();
    }
}
