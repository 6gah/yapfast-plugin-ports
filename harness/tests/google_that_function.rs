//! Google That, function pass: what reaches `messages.send` from a real room.
use ports_harness::{Fake, real};
use serde_json::json;

fn no_internal_ids(text: &str) {
    for bad in ["discord:", "d:1", "n:", "e:", "t:1"] {
        assert!(!text.contains(bad), "`{bad}` leaked into {text}");
    }
}

#[test]
fn the_link_goes_to_the_room_the_command_was_typed_in() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let dm = real::dm_room(real::DM_CHANNEL);
    let mut fake = Fake::new("google-that").start();
    for room in [&room, &dm] {
        fake.clear();
        assert_eq!(fake.command_in("googlethat", json!({ "input": "  yapfast plugins  " }), room), json!("none"));
        let sent = fake.last("messages.send");
        assert_eq!(sent["room"], json!(room), "the exact room id the host handed the command");
        assert_eq!(sent["body"], "https://www.google.com/search?q=yapfast%20plugins");
        no_internal_ids(sent["body"].as_str().unwrap());
    }
    fake.assert_clean();
}

#[test]
fn a_query_with_mention_text_is_only_encoded() {
    let mut fake = Fake::new("google-that").start();
    let room = real::room(real::GUILD, real::CHANNEL);
    fake.command_in("googlethat", json!({ "input": "<@1206166457415639041> & more?" }), &room);
    let body = fake.last("messages.send")["body"].as_str().unwrap().to_owned();
    assert_eq!(body, "https://www.google.com/search?q=%3C%401206166457415639041%3E%20%26%20more%3F");
}

#[test]
fn every_setting_changes_the_wire_text() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let cases = [
        (json!({ "engine": "Bing", "hyperlink": false, "embed": true }), "https://www.bing.com/search?q=a%20b"),
        (json!({ "engine": "Google", "hyperlink": false, "embed": false }), "<https://www.google.com/search?q=a%20b>"),
        (json!({ "engine": "Google", "hyperlink": true, "embed": true }), "[a b](https://www.google.com/search?q=a%20b)"),
        (json!({ "engine": "Google", "hyperlink": true, "embed": false }), "[a b](<https://www.google.com/search?q=a%20b>)"),
        (json!({ "engine": "Google", "custom": "https://x.test/s?q=", "hyperlink": false, "embed": true }), "https://x.test/s?q=a%20b"),
    ];
    for (settings, want) in cases {
        let mut builder = Fake::new("google-that");
        for (key, value) in settings.as_object().unwrap() {
            builder = builder.setting(key, value.clone());
        }
        let mut fake = builder.start();
        fake.command_in("googlethat", json!({ "input": "a b" }), &room);
        assert_eq!(fake.last("messages.send")["body"], want, "{settings}");
    }
}
