//! Better Sessions, function test with Discord's real session shape (a long
//! `id_hash`): a new device is told in words, never by its hash, and the
//! settings choose how and what is said. The port holds no Discord ids.
use ports_harness::{Fake, ok};
use serde_json::json;

const HASH_A: &str = "mXq1u0P8v3R2c5G7t9Yw4eL6nB1dZ0aKsJhF2oIpVxM=";
const HASH_B: &str = "Qe7Zk3Lw9Td1Vb5Ny8Hr2Fs6Gu4Jc0XmAoPiEtKgWl+=";

fn list() -> serde_json::Value {
    json!([
        { "id_hash": HASH_A, "last_used": "2026-01-01T00:00:00.000000+00:00", "os": "Linux", "platform": "Firefox", "location": "Berlin, Germany" },
        { "id_hash": HASH_B, "last_used": "2025-12-31T10:00:00+00:00", "os": "Windows", "platform": "Chrome", "location": "Oslo, Norway" }
    ])
}

fn start() -> ports_harness::Builder {
    Fake::new("better-sessions")
        .answer("account.sessions", |_| ok(list()))
        .answer("app.locale", |_| ok(json!({ "utc_offset_minutes": 0 })))
        .stored("sessions", json!({ HASH_A: { "name": "Laptop", "new": false } }))
}

#[test]
fn the_new_device_is_told_in_words_and_the_settings_pick_how() {
    let mut fake = start().start();
    let sent = fake.called_with("notify.send");
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["text"], "New session: Windows \u{b7} Chrome \u{b7} Oslo, Norway");
    assert!(!sent[0].to_string().contains(HASH_B));
    // The own name is used where asked.
    fake.change(json!({ "how": "toast", "new_text": "$name = $os" }));
    fake.assert_clean();
    let fake = start().setting("how", json!("both")).setting("new_text", json!("$os signed in as $name")).start();
    assert_eq!(fake.last("notify.send")["text"], "Windows signed in as Windows \u{b7} Chrome", "{:?}", fake.called_with("notify.send"));
    assert!(fake.toasts.iter().any(|t| t.contains("Windows signed in")), "{:?}", fake.toasts);
    for text in fake.toasts.iter().chain(fake.logs.iter()) {
        assert!(!text.contains(HASH_B), "the hash leaked: {text}");
    }
}

#[test]
fn a_real_length_hash_still_draws_a_page_the_host_takes_and_renames() {
    // The host refuses a widget id over 64 plain characters: a 44-character hash must not become one.
    let mut fake = start().start();
    let page = fake.slots["settings.page"].to_string();
    let at = page.find("rename.").expect("a rename button");
    let id: String = page[at..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '.').collect();
    assert!(id.len() <= 64, "{id}");
    fake.click("settings.page", &id, "");
    assert!(fake.slots.contains_key("dialog"), "the rename dialog opens");
    fake.assert_clean();
}
