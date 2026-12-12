//! Message Latency in the helper: a late message gets a note, a prompt one doesn't.
use ports_harness::Fake;
use serde_json::json;

const NOW: u64 = 1_767_225_600_000;

fn id_at(ms: u64) -> String {
    (((ms - 1_420_070_400_000) << 22) | 5).to_string()
}

fn message(id: &str) -> serde_json::Value {
    json!({ "id": id, "room": "discord:1:2", "body": "hi", "at": 1,
            "author": { "id": "7", "name": "ada" } })
}

#[test]
fn late_messages_are_marked() {
    let mut fake = Fake::new("message-latency").start();
    let late = id_at(NOW - 7_000);
    let prompt = id_at(NOW - 300);
    fake.event("message_create", Some("discord:1:2"), Some("7"), false, message(&late));
    fake.event("message_create", Some("discord:1:2"), Some("7"), false, message(&prompt));
    assert!(fake.called_with("ui.redecorate").len() >= 1);
    let marked = fake.decorate("discord:1:2", &format!("d:{late}"), "7", "hi", false);
    assert_eq!(marked["author"][0]["text"], "7 s", "{marked}");
    assert_eq!(marked["author"][0]["tooltip"], "This message was sent with a delay of 7 s.");
    assert_eq!(marked["author"][0]["tone"], "danger", "7 s is over twice the 2 s threshold: {marked}");
    let none = fake.decorate("discord:1:2", &prompt, "7", "hi", false);
    assert!(none.is_null() || none.get("author").is_none(), "{none}");
    let very = id_at(NOW - 75_000);
    fake.event("message_create", Some("discord:1:2"), Some("7"), false, message(&very));
    let warned = fake.decorate("discord:1:2", &format!("d:{very}"), "7", "sorry, my train went into a tunnel", false);
    assert_eq!(warned["author"][0]["text"], "1 min 15 s", "{warned}");
    assert_eq!(warned["author"][0]["tone"], "danger");
    let near = id_at(NOW - 3_000);
    fake.event("message_create", Some("discord:1:2"), Some("7"), false, message(&near));
    let gold = fake.decorate("discord:1:2", &format!("d:{near}"), "7", "on my way", false);
    assert_eq!(gold["author"][0]["tone"], "warning", "{gold}");
    assert!(gold["author"][0].get("colour").is_none(), "{gold}");
    fake.keep_drawings("message-latency");
    // Your own are marked too, as the original's Ignore self starts off.
    let mine = |id: &str| json!({ "id": id, "room": "discord:1:2", "body": "hi", "at": 1, "author": { "id": "9", "name": "me", "own": true } });
    let own = id_at(NOW - 6_000);
    fake.event("message_create", Some("discord:1:2"), Some("9"), true, mine(&own));
    assert!(!fake.decorate("discord:1:2", &format!("d:{own}"), "9", "hi", true)["author"].is_null());
    fake.change(json!({ "own": false }));
    let later = id_at(NOW - 6_000) ;
    let later = format!("{}", later.parse::<u64>().unwrap() + 1);
    fake.event("message_create", Some("discord:1:2"), Some("9"), true, mine(&later));
    let left = fake.decorate("discord:1:2", &format!("d:{later}"), "9", "hi", true);
    assert!(left.is_null() || left["author"].is_null(), "{left}");
    fake.change(json!({ "show": "both" }));
    let both = fake.decorate("discord:1:2", &format!("d:{late}"), "7", "hi", false);
    assert_eq!(both["annotation"]["tone"], "danger", "{both}");
    assert!(both["author"].is_array(), "{both}");
    fake.change(json!({ "show": "line" }));
    let line = fake.decorate("discord:1:2", &format!("d:{late}"), "7", "hi", false);
    assert!(line.get("author").is_none() && line["annotation"]["text"].as_str().unwrap().contains("7 s"), "{line}");
    fake.assert_clean();
}
