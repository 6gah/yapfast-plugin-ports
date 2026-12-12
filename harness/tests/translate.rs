//! Translate in the helper: a message's menu row reads it, asks Google, and
//! shows the translation in a dialog and under the message; the draft button
//! rewrites the draft.
use ports_harness::{Fake, http_text, ok, words};
use serde_json::json;

#[test]
fn a_message_is_translated() {
    let mut fake = Fake::new("translate")
        .setting("show", json!("both"))
        .answer("messages.get", |_| ok(json!({ "id": "7", "room": "discord:1:2", "body": "bonjour le monde", "at": 0,
            "author": { "id": "1", "name": "zoe" } })))
        .start();
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({}));
    fake.menu("translate", "e:7");
    assert_eq!(fake.last("messages.get"), json!({ "room": "discord:1:2", "message": "7" }));
    let asked = fake.finish("http.fetch", http_text(200, r#"{"sentences":[{"trans":"hello world","orig":"bonjour le monde"}],"src":"fr"}"#));
    assert!(asked["url"].as_str().unwrap().contains("tl=en") && asked["url"].as_str().unwrap().contains("q=bonjour%20le%20monde"));
    let shown = words(&fake.slots["dialog"]);
    assert!(shown.contains("hello world") && shown.contains("bonjour le monde"), "{shown}");
    let decoration = fake.decorate("discord:1:2", "7", "1", "bonjour le monde", false);
    assert_eq!(decoration["annotation"]["text"], "hello world (translated from French)");
    fake.keep_drawings("translate");
    fake.assert_clean();
}

#[test]
fn the_draft_and_deepl() {
    let mut fake = Fake::new("translate")
        .setting("service", json!("deepl"))
        .setting("deepl_key", json!("abc:fx"))
        .answer("composer.get_draft", |_| ok(json!("good morning")))
        .start();
    fake.click("composer", "draft", "discord:1:2");
    let asked = fake.finish("http.fetch", http_text(200, r#"{"translations":[{"detected_source_language":"EN","text":"buenos días"}]}"#));
    assert_eq!(asked["url"], "https://api-free.deepl.com/v2/translate");
    assert!(asked["headers"].to_string().contains("DeepL-Auth-Key abc:fx"));
    assert_eq!(fake.last("composer.set_draft"), json!({ "room": "discord:1:2", "body": "buenos días" }));
}

#[test]
fn a_translation_redraws_its_row_at_once() {
    let mut fake = Fake::new("translate")
        .answer("messages.get", |_| ok(json!({ "id": "d:7", "room": "discord:1:2", "body": "hallo", "at": 0, "author": { "id": "1", "name": "zoe" } })))
        .start();
    fake.menu("translate", "d:7");
    fake.finish("http.fetch", http_text(200, r#"{"sentences":[{"trans":"hello"}],"src":"de"}"#));
    assert_eq!(fake.called_with("ui.redecorate").len(), 1);
}

#[test]
fn prefixes_exceptions_the_original_and_the_backup() {
    let mut fake = Fake::new("translate")
        .setting("send_original", json!(true))
        .setting("backup", json!("deepl_pro"))
        .setting("deepl_key", json!("pro-key"))
        .answer("composer.get_draft", |_| ok(json!("$de good !morning")))
        .start();
    // The hover bar has its own Translate button, as BD Translator's quick button.
    assert!(words(&fake.slots["message.actions"]).contains("Translate"));
    fake.click("composer", "draft", "discord:1:2");
    // $de picks German and comes off; !morning is kept out of the request.
    let asked = fake.finish("http.fetch", http_text(500, "down"));
    let url = asked["url"].as_str().unwrap().to_owned();
    assert!(url.contains("tl=de") && url.contains("q=good%20%7B%7B0%7D%7D"), "{url}");
    // Google failed: DeepL Pro is asked once, at api.deepl.com.
    let asked = fake.finish("http.fetch", http_text(200, r#"{"translations":[{"detected_source_language":"EN","text":"gut {{0}}"}]}"#));
    assert_eq!(asked["url"], "https://api.deepl.com/v2/translate");
    assert_eq!(fake.last("composer.set_draft")["body"], "gut morning\n\n> *good !morning*");
    fake.assert_clean();
}

#[test]
fn the_hover_button_translates_its_message() {
    let mut fake = Fake::new("translate")
        .setting("from", json!("fr"))
        .setting("to", json!("de"))
        .answer("messages.get", |_| ok(json!({ "id": "d:7", "room": "discord:1:2", "body": "bonjour", "at": 0, "author": { "id": "1", "name": "zoe" } })))
        .start();
    fake.event("room_selected", Some("discord:1:2"), None, true, json!({}));
    fake.click("message.actions", "translate", "d:7");
    let asked = fake.finish("http.fetch", http_text(200, r#"{"sentences":[{"trans":"hallo"}],"src":"fr"}"#));
    assert!(asked["url"].as_str().unwrap().contains("sl=fr&tl=de"));
    fake.change(json!({ "hover_button": false }));
    assert!(!fake.slots.contains_key("message.actions"));
}

#[test]
fn the_settings_page_is_in_sections() {
    let mut fake = ports_harness::Fake::new("translate").start();
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("settings_form") && page.contains("\"Your messages\"") && page.contains("\"Languages\""), "{page}");
    assert!(page.contains("\"lang.to\"") && page.contains("Detect language"), "{page}");
    fake.keep_drawings("translate-settings");
    // The search narrows the dropdowns; picking a name stores its code.
    fake.set_widget("settings.page", "lang.find", "span", "");
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("Spanish") && !page.contains("Afrikaans"), "{page}");
    fake.set_widget("settings.page", "lang.to", "Spanish", "");
    assert_eq!(fake.last("settings.set"), json!({ "key": "to", "value": "es" }));
    fake.assert_clean();
}
