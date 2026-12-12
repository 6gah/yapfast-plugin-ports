//! Message Link Tooltip in the helper: a link to a held message gets a line
//! over it saying what the message says; one from elsewhere says Loading…,
//! is fetched, and redraws when it lands.
use ports_harness::{Fake, denied, ok, pending};
use serde_json::json;

const G: &str = "111111111111111111";
const C: &str = "222222222222222222";
const M: &str = "333333333333333333";

fn room() -> String {
    format!("discord:{G}:{C}")
}

#[test]
fn a_linked_message_shows_on_hover() {
    let mut fake = Fake::new("message-link-tooltip")
        .answer("rooms.list", |_| ok(json!([{ "id": format!("discord:{G}:{C}"), "name": "general", "server": G, "network": "discord" }])))
        .answer("servers.list", |_| ok(json!([{ "id": G, "name": "Fox Den", "muted": false }])))
        .answer("messages.history", |_| ok(json!([{ "id": format!("d:{M}"), "room": format!("discord:{G}:{C}"),
            "body": "the plan\nis ready", "at": 1_767_225_600_000u64, "author": { "id": "5", "name": "cy", "display_name": "Cy" },
            "attachments": [{ "id": "a", "name": "plan.pdf", "bytes": 10, "media": "discord://a" }] }])))
        .start();
    fake.event("room_selected", Some(&room()), None, true, json!({}));
    let url = format!("https://discord.com/channels/{G}/{C}/{M}");
    let decoration = fake.decorate(&room(), "d:900", "6", &format!("look: {url}."), false);
    assert_eq!(decoration["tooltips"], json!([{ "link": url, "text": "[#general] Cy: the plan is ready 📎 plan.pdf" }]), "{decoration}");
    assert!(fake.called_with("messages.get").is_empty(), "a held message isn't fetched again");
    fake.keep_drawings("message-link-tooltip");

    fake.change(json!({ "author": false, "attachments": false, "time": true, "channel": false }));
    let decoration = fake.decorate(&room(), "d:900", "6", &url, false);
    let text = decoration["tooltips"][0]["text"].as_str().unwrap();
    assert!(text.ends_with("] the plan is ready") && (text.starts_with("[1 Jan 2026, ") || text.starts_with("[31 Dec 2025, ")), "{text}");
    // On link off: no tooltips at all.
    fake.change(json!({ "on_link": false }));
    assert!(fake.decorate(&room(), "d:901", "6", &url, false).is_null());
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("\"Tooltips\"") && page.contains("\"What a tooltip shows\"") && page.contains("on_link"), "{page}");
    fake.assert_clean();
}

#[test]
fn a_message_from_elsewhere_loads_then_redraws() {
    let mut fake = Fake::new("message-link-tooltip")
        .answer("rooms.list", |_| ok(json!([])))
        .answer("servers.list", |_| ok(json!([{ "id": "777777777777777777", "name": "Elsewhere", "muted": false }])))
        .answer("messages.get", |_| pending("later"))
        .start();
    let url = "https://discord.com/channels/777777777777777777/888888888888888888/999999999999999999";
    // The row says Loading… at once; the message is asked for from a timer,
    // never inside the 16 ms a decoration has.
    let first = fake.decorate("discord:1:2", "d:5", "6", url, false);
    assert_eq!(first["tooltips"][0]["text"], "Loading the linked message…");
    assert!(fake.called_with("messages.get").is_empty(), "nothing asked inside the decoration");
    assert_eq!(fake.last("timers.after"), json!({ "interval_ms": 50, "tag": "fetch" }));
    fake.decorate("discord:1:2", "d:5", "6", url, false);
    fake.tick("fetch");
    assert_eq!(fake.last("messages.get"), json!({ "room": "discord:777777777777777777:888888888888888888", "message": "999999999999999999" }));
    assert_eq!(fake.called_with("messages.get").len(), 1, "asked once");
    let before = fake.called_with("ui.redecorate").len();
    fake.finish("messages.get", ok(json!({ "id": "d:999999999999999999", "room": "discord:777777777777777777:888888888888888888",
        "body": "from another server", "at": 0, "author": { "id": "7", "name": "dee" } })));
    assert_eq!(fake.called_with("ui.redecorate").len(), before + 1);
    let again = fake.decorate("discord:1:2", "d:5", "6", url, false);
    assert_eq!(again["tooltips"][0]["text"], "[Elsewhere] dee: from another server");

    // One it can't read says so, once.
    let gone = "https://discord.com/channels/@me/123456789012345678/123456789012345679";
    fake.decorate("discord:1:2", "d:6", "6", gone, false);
    fake.tick("fetch");
    fake.finish("messages.get", denied("no access"));
    let refused = fake.decorate("discord:1:2", "d:6", "6", gone, false);
    assert!(refused["tooltips"][0]["text"].as_str().unwrap().starts_with("Yapfast can't read this message"));
    assert_eq!(fake.called_with("messages.get").len(), 2);
    fake.assert_clean();
}
