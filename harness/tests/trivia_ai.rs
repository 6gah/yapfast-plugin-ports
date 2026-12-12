//! Trivia AI in the helper: the menu row asks the service and hands back the answer.
use ports_harness::{Fake, ok};
use serde_json::json;

fn message(id: &str, body: &str, own: bool) -> serde_json::Value {
    json!({ "id": id, "room": "discord:1:2", "body": body, "at": 1,
            "author": { "id": "7", "name": "ada", "display_name": "Ada", "own": own } })
}

#[test]
fn a_message_is_answered() {
    let mut fake = Fake::new("trivia-ai")
        .setting("api_key", json!("sk-test"))
        .setting("context", json!(1))
        .answer("messages.get", |_| ok(message("9", "What is the capital of France?", false)))
        .answer("messages.history", |_| ok(json!([message("8", "quiz time", false)])))
        .answer("account.me", |_| ok(json!({ "id": "1", "name": "bo" })))
        .start();
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({}));
    fake.menu("answer", "d:9");
    let waiting = fake.waiting("http.fetch");
    assert_eq!(waiting.len(), 1);
    assert_eq!(waiting[0]["url"], "https://openrouter.ai/api/v1/chat/completions");
    let body: serde_json::Value = serde_json::from_slice(&unbase64(waiting[0]["body_base64"].as_str().unwrap())).unwrap();
    assert_eq!(body["messages"][1]["content"], "Ada: quiz time");
    assert_eq!(body["messages"][2]["content"], "Ada: What is the capital of France?");
    assert!(body["messages"][0]["content"].as_str().unwrap().contains("Current user: bo"));
    assert!(waiting[0]["headers"].to_string().contains("Bearer sk-test"));
    fake.finish("http.fetch", ports_harness::http_text(200, r#"{"choices":[{"message":{"content":"Paris"}}]}"#));
    assert_eq!(fake.last("composer.set_draft"), json!({ "room": "discord:1:2", "body": "Paris" }));
    fake.assert_clean();
}

#[test]
fn the_hover_bar_button_answers_too() {
    let mut fake = Fake::new("trivia-ai")
        .setting("api_key", json!("sk-test"))
        .answer("messages.get", |_| ok(message("9", "What is the capital of France?", false)))
        .answer("account.me", |_| ok(json!({ "id": "1", "name": "bo" })))
        .start();
    let button = &fake.slots["message.actions"]["rows"][0]["cells"][0];
    assert_eq!((button["id"].clone(), button["tooltip"].clone()), (json!("answer"), json!("Answer with AI")));
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({}));
    fake.click("message.actions", "answer", "d:9");
    assert_eq!(fake.waiting("http.fetch").len(), 1);
    fake.assert_clean();
}

#[test]
fn a_missing_key_and_a_failure_say_so() {
    let mut fake = Fake::new("trivia-ai").start();
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({}));
    fake.menu("answer", "d:9");
    assert!(fake.toasts.iter().any(|t| t.contains("API settings are incomplete")));
    assert!(fake.called_with("http.fetch").is_empty());
}

#[test]
fn a_late_answer_yapfast_refuses_is_shown_instead() {
    let mut fake = Fake::new("trivia-ai")
        .setting("api_key", json!("sk-test"))
        .answer("messages.get", |_| ok(message("9", "Which planet is known as the Red Planet, and why does it look that colour from Earth?", false)))
        .answer("account.me", |_| ok(json!({ "id": "1", "name": "bo" })))
        .answer("composer.set_draft", |_| ports_harness::denied("no recent click"))
        .start();
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({}));
    fake.menu("answer", "d:9");
    fake.finish("http.fetch", ports_harness::http_text(200, r#"{"choices":[{"message":{"content":"Mars. Its surface is covered in iron oxide dust, rust, which scatters red light, so it looks orange-red to us."}}]}"#));
    let dialog = ports_harness::words(&fake.slots["dialog"]);
    assert!(dialog.contains("Mars"), "{dialog}");
    fake.keep_drawings("trivia-ai");
}

#[test]
fn a_service_error_is_said() {
    let mut fake = Fake::new("trivia-ai")
        .setting("api_key", json!("sk-test"))
        .answer("messages.get", |_| ok(message("9", "2+2?", false)))
        .start();
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({}));
    fake.menu("answer", "d:9");
    fake.finish("http.fetch", ports_harness::http_text(401, r#"{"error":"bad key"}"#));
    assert!(fake.toasts.iter().any(|t| t.contains("401")), "{:?}", fake.toasts);
    assert!(fake.called_with("composer.set_draft").is_empty());
}

fn unbase64(text: &str) -> Vec<u8> {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = Vec::new();
    let (mut bits, mut have) = (0u32, 0);
    for byte in text.bytes().filter(|b| *b != b'=') {
        bits = bits << 6 | ALPHABET.iter().position(|a| *a == byte).unwrap() as u32;
        have += 6;
        if have >= 8 {
            have -= 8;
            out.push((bits >> have) as u8);
            bits &= (1 << have) - 1;
        }
    }
    out
}

#[test]
fn the_page_has_the_prompt_as_a_text_area() {
    let mut fake = Fake::new("trivia-ai").start();
    fake.input(json!({ "kind": "widget", "slot": "settings.page", "id": "#opened", "value": "", "subject": "" }));
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("\"textarea\"") && page.contains("\"id\":\"system_prompt\"") && page.contains("Current user: {current_user}"), "{page}");
    assert!(page.contains("\"Model\"") && page.contains("\"Messages\"") && page.contains("self_assistant"), "{page}");
    assert!(!page.contains("\"system\",\"max_tokens\""), "the prompt isn't drawn twice");
    fake.set_widget("settings.page", "system_prompt", "Be brief.\nAnswer in French.", "");
    assert_eq!(fake.last("storage.set")["value"], "Be brief.\nAnswer in French.", "a prompt of several lines is kept");
    fake.keep_drawings("trivia-ai-page");
    fake.assert_clean();
}
