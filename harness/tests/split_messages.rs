//! Split Large Messages in the helper: a long draft goes out as its first
//! part, and each timer sends the next.
use ports_harness::Fake;
use serde_json::json;

#[test]
fn a_long_draft_is_sent_in_parts() {
    let mut fake = Fake::new("split-messages").setting("limit", json!(100)).start();
    let text = (0..40).map(|n| format!("line {n}")).collect::<Vec<_>>().join("\n");
    let outcome = fake.send("discord:1:2", &text);
    let first = outcome["changed"]["draft"]["body"].as_str().unwrap().to_owned();
    assert!(first.chars().count() <= 100 && first.starts_with("line 0"));
    // Calls the hook posts can come after its answer.
    fake.settle();
    assert_eq!(fake.last("timers.after")["interval_ms"], 1000, "Equicord's default second");
    let mut sent = vec![first];
    for _ in 0..10 {
        fake.tick("next-part");
    }
    for part in fake.called_with("messages.send") {
        assert_eq!(part["room"], "discord:1:2");
        sent.push(part["body"].as_str().unwrap().to_owned());
    }
    assert!(sent.len() >= 3);
    assert_eq!(sent.join("\n"), text);
    assert_eq!(fake.send("discord:1:2", "short"), json!("unchanged"));
    fake.assert_clean();
}

#[test]
fn half_second_delays_txt_files_and_the_most_parts() {
    let mut fake = Fake::new("split-messages").setting("limit", json!(100)).setting("delay", json!(1.5)).start();
    let text = (0..40).map(|n| format!("line {n}")).collect::<Vec<_>>().join("\n");
    fake.send("discord:1:2", &text);
    fake.settle();
    assert_eq!(fake.last("timers.after")["interval_ms"], 1500);
    // BetterDiscord's attachment limit: over it, one .txt file instead.
    fake.change(json!({ "txt_after": 150 }));
    let outcome = fake.send("discord:1:3", &text);
    assert!(outcome.to_string().contains("Sent as a .txt file"), "{outcome}");
    fake.settle();
    let sent = fake.last("messages.send");
    assert_eq!(sent["attachments"][0]["name"], "message.txt");
    // Most parts 2, dropping the rest.
    let mut fake = Fake::new("split-messages").setting("limit", json!(100)).setting("most", json!(2)).setting("over_most", json!("drop")).start();
    fake.send("discord:1:4", &text);
    for _ in 0..10 {
        fake.tick("next-part");
    }
    assert_eq!(fake.called_with("messages.send").len(), 1, "one more part, then no more");
}

#[test]
fn the_settings_page_is_in_sections() {
    let fake = ports_harness::Fake::new("split-messages").start();
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("settings_form") && page.contains("\"Sending\""), "{page}");
    fake.keep_drawings("split-messages-settings");
}
