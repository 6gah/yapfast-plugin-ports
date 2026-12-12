//! More Commands in the helper: answers are sent, or shown, by command.
use ports_harness::{Fake, http_text};
use serde_json::json;

#[test]
fn text_commands_send_their_answer() {
    let mut fake = Fake::new("more-commands").start();
    assert_eq!(fake.command("choose", json!({ "choices": "tea, coffee" })), json!("none"));
    let body = fake.last("messages.send")["body"].as_str().unwrap().to_owned();
    assert!(body == "I choose: tea" || body == "I choose: coffee", "{body}");
    fake.command("transform", json!({ "text": "Hello", "how": "reverse", "repeat": 2 }));
    assert_eq!(fake.last("messages.send")["body"], "olleH olleH");
    fake.command("wordcount", json!({ "text": "one two  three" }));
    assert_eq!(fake.last("messages.send")["body"], "3 words, 11 letters");
    fake.command("rolldice", json!({ "sides": 6, "count": 3 }));
    assert!(fake.last("messages.send")["body"].as_str().unwrap().starts_with("🎲 Rolled 3d6: "));
    fake.command("randomnumber", json!({ "min": 7, "max": 7 }));
    assert_eq!(fake.last("messages.send")["body"], "🔢 7");
    assert_eq!(fake.last("messages.send")["room"], "discord:1:2");
    fake.assert_clean();
}

#[test]
fn answers_can_stay_private_and_one_option_is_refused() {
    let mut fake = Fake::new("more-commands").setting("send", json!(false)).setting("ball", json!([{ "answer": "Yes." }])).start();
    assert_eq!(fake.command("ask", json!({ "question": "ready?" }))["notice"]["text"], "🎱 ready?\nYes.");
    assert!(fake.called_with("messages.send").is_empty());
    assert!(fake.command("choose", json!({ "choices": "only one" }))["failed"].is_object());
    assert!(fake.command("gettime", json!({ "hours": 2 }))["notice"]["text"].as_str().unwrap().ends_with("UTC+2"));
}

#[test]
fn an_animal_picture_link_is_sent_when_the_service_answers() {
    let mut fake = Fake::new("more-commands").start();
    fake.command("randomanimal", json!({ "animal": "dog" }));
    assert!(fake.last("http.fetch")["url"].as_str().unwrap().starts_with("https://api.thedogapi.com/"));
    fake.finish("http.fetch", http_text(200, r#"[{"url":"https://cdn.example/dog.jpg"}]"#));
    assert_eq!(fake.last("messages.send")["body"], "https://cdn.example/dog.jpg");
    fake.assert_clean();
}

#[test]
fn the_originals_other_commands() {
    let mut fake = Fake::new("more-commands").setting("send", json!(false)).start();
    assert_eq!(fake.command("ping", json!({}))["notice"]["text"], "Pong!");
    assert_eq!(fake.command("mock", json!({ "message": "stop it" }))["notice"]["text"], "sToP iT");
    assert_eq!(fake.command("morse", json!({ "text": "sos" }))["notice"]["text"], "... --- ...");
    assert_eq!(fake.command("face", json!({ "face": "smug", "message": "well" }))["notice"]["text"], "well ಠ_ಠ");
    assert!(fake.command("slap", json!({ "victim": "Bob" }))["notice"]["text"].as_str().unwrap().contains("Bob around a bit with a large trout"));
    assert_eq!(fake.command("freaky", json!({}))["notice"]["text"], "𝓯𝓻𝓮𝓪𝓴𝔂");
    assert!(fake.command("morse", json!({ "text": "!!!" }))["failed"].is_object());
    assert_eq!(fake.send("discord:1:2", "really"), json!("unchanged"), "uwu for every message is off");
    fake.assert_clean();
    fake.keep_drawings("more-commands");

    let mut uwu = Fake::new("more-commands").setting("uwu_every", json!(true)).start();
    let changed = uwu.send("discord:1:2", "hello there");
    assert!(changed["changed"]["draft"]["body"].as_str().unwrap().starts_with("hewwo thewe "), "{changed}");
    assert_eq!(uwu.send("discord:1:2", "```rust\nlet r = 1;\n```"), json!("unchanged"));
}
