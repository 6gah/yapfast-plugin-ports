//! Badges (lite), function test: the user menu target is a BARE snowflake (or
//! `discord:<snowflake>` from a timeline row); `people.get`/`people.badges`
//! must get the bare one.
use ports_harness::real;
use ports_harness::{Fake, ok, words};
use serde_json::json;

fn fake() -> Fake {
    Fake::new("badges-lite")
        .answer("people.get", |payload| {
            let id = payload["person"].as_str().unwrap_or_default();
            if id == real::ALICE { ok(json!({ "id": id, "name": "alice", "display_name": "Alice", "own": false })) } else { ports_harness::denied("nobody") }
        })
        .answer("people.badges", |_| ok(json!([{ "id": "x", "description": "Active Developer", "icon": "https://cdn.discordapp.com/b.png" }])))
        .start()
}

#[test]
fn both_id_shapes_reach_the_host_bare() {
    for target in [real::ALICE.to_owned(), real::person_id(real::ALICE)] {
        let mut fake = fake();
        fake.menu("badges", &target);
        for method in ["people.get", "people.badges"] {
            assert_eq!(fake.last(method), json!({ "person": real::ALICE }), "{method} for {target}");
        }
        let shown = words(&fake.slots["dialog"]);
        assert!(shown.starts_with("Alice's Badges") && shown.contains("Active Developer"), "{shown}");
        assert!(!shown.contains("discord:") && !shown.contains(real::ALICE), "{shown}");
        fake.assert_clean();
    }
}
