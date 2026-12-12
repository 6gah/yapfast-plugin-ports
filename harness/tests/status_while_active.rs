//! Status While Active in the helper: joining a call changes the status,
//! leaving puts back the one you had.
use ports_harness::{Fake, ok};
use serde_json::json;

#[test]
fn the_status_follows_the_call() {
    let mut fake = Fake::new("status-while-active").answer("account.me", |_| ok(json!({ "id": "1", "name": "me", "status": "idle" }))).start();
    fake.event("voice_state", None, None, true, json!({ "room": "discord:1:9", "name": "Lounge", "phase": "connected", "people": [] }));
    assert_eq!(fake.last("discord.set_status"), json!({ "status": "dnd" }));
    assert_eq!(fake.storage["saved"], json!("idle"));
    fake.clear();
    fake.event("voice_state", None, None, true, json!({ "room": "discord:1:9", "name": "Lounge", "phase": "connected", "people": [{ "id": "2" }] }));
    assert!(fake.called_with("discord.set_status").is_empty(), "once per call");
    fake.event("voice_state", None, None, true, json!({ "room": null, "people": [] }));
    assert_eq!(fake.last("discord.set_status"), json!({ "status": "idle" }));
    assert!(fake.storage.get("saved").is_none());
    fake.assert_clean();
}
