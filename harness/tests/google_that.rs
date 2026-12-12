//! Google That in the helper: the command sends a search link.
use ports_harness::Fake;
use serde_json::json;

#[test]
fn the_command_sends_a_link() {
    let mut fake = Fake::new("google-that").start();
    assert_eq!(fake.command("googlethat", json!({ "input": "yapfast plugins" })), json!("none"));
    assert_eq!(
        fake.last("messages.send"),
        json!({ "room": "discord:1:2", "body": "https://www.google.com/search?q=yapfast%20plugins" })
    );
    fake.assert_clean();
}

#[test]
fn settings_change_the_link() {
    let mut fake = Fake::new("google-that")
        .setting("engine", json!("DuckDuckGo"))
        .setting("hyperlink", json!(true))
        .setting("embed", json!(false))
        .start();
    fake.command("googlethat", json!({ "input": "a b" }));
    assert_eq!(fake.last("messages.send")["body"], "[a b](<https://duckduckgo.com/?q=a%20b>)");
}
