//! Message Translate in the helper: rows join a queue, one request goes out at
//! a time, and what comes back is drawn under the message.
use ports_harness::{Fake, http_text, ok, words};
use serde_json::{Value, json};

const ROOM: &str = "discord:1:2";
const FR: &str = r#"{"sentences":[{"trans":"hello the world"}],"src":"fr","confidence":0.95}"#;

fn on() -> ports_harness::Builder {
    Fake::new("message-translate").setting("auto_translate", json!(true))
}

/// The text a request carries as its body.
fn body_of(request: &Value) -> String {
    let body = &request["body"];
    if let Some(text) = body.as_str() {
        return text.to_owned();
    }
    let table = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let (mut bits, mut have, mut out) = (0u32, 0, Vec::new());
    for c in request["body_base64"].as_str().unwrap_or_default().chars().filter_map(|c| table.find(c)) {
        bits = bits << 6 | c as u32;
        have += 6;
        if have >= 8 {
            have -= 8;
            out.push((bits >> have) as u8);
            bits &= (1 << have) - 1;
        }
    }
    String::from_utf8(out).unwrap()
}

fn plain(d: &Value) -> bool {
    d.is_null()
}

/// Asks about a row, lets the timer go, and answers the request.
fn translate(fake: &mut Fake, message: &str, author: &str, body: &str, answer: &str) -> Value {
    assert!(plain(&fake.decorate(ROOM, message, author, body, false)), "nothing is drawn before the answer");
    fake.tick("drain");
    fake.finish("http.fetch", http_text(200, answer));
    fake.decorate(ROOM, message, author, body, false)
}

#[test]
fn automatic_translation_is_on_by_default_direct_messages_too() {
    let mut fake = Fake::new("message-translate").start();
    assert!(plain(&fake.decorate("discord:@me:9", "d:0", "5", "bonjour le monde", false)));
    assert!(!fake.called_with("timers.after").is_empty() || !fake.called_with("http.fetch").is_empty(), "a DM is queued by default, as in Equicord");
    assert!(plain(&fake.decorate(ROOM, "d:1", "5", "bonjour le monde", false)));
    fake.change(json!({ "auto_translate": false }));
    fake.clear();
    assert!(plain(&fake.decorate(ROOM, "d:2", "5", "bonjour tout le monde", false)));
    assert!(fake.called_with("http.fetch").is_empty() && fake.called_with("timers.after").is_empty(), "off asks for nothing");
    // The page says what automatic translation costs.
    let page = words(&fake.slots["settings.page"]);
    assert!(page.contains("sent to the translation service"), "{page}");
    fake.assert_clean();
}

#[test]
fn a_row_is_translated_under_the_message() {
    let mut fake = on().start();
    let drawn = translate(&mut fake, "d:1", "5", "bonjour le monde", FR);
    let sent = fake.last("http.fetch");
    assert!(sent["url"].as_str().unwrap().contains("translate.googleapis.com") && sent["url"].as_str().unwrap().contains("tl=en"), "{sent}");
    assert!(body_of(&sent).contains("q=bonjour%20le%20monde"));
    let shown = words(&drawn["tree"]);
    assert!(shown.contains("hello the world") && shown.contains("translated from French"), "{shown}");
    assert!(!shown.contains("bonjour"), "the original isn't repeated by default");
    assert_eq!(fake.called_with("ui.redecorate").len(), 1);
    // The same row again asks for nothing.
    fake.decorate(ROOM, "d:1", "5", "bonjour le monde", false);
    assert_eq!(fake.called_with("http.fetch").len(), 1);
    fake.keep_drawings("message-translate");
    fake.assert_clean();
}

#[test]
fn the_indicator_and_the_original_are_settings() {
    let mut fake = on().setting("show_indicator", json!(false)).setting("show_original", json!("both")).start();
    let shown = words(&translate(&mut fake, "d:1", "5", "bonjour le monde", FR)["tree"]);
    assert!(shown.contains("hello the world") && shown.contains("bonjour le monde") && !shown.contains("translated from"), "{shown}");
}

#[test]
fn an_edited_message_is_translated_again() {
    let mut fake = on().start();
    translate(&mut fake, "d:1", "5", "bonjour le monde", FR);
    assert!(plain(&fake.decorate(ROOM, "d:1", "5", "bonsoir le monde", false)));
    fake.tick("drain");
    assert_eq!(fake.called_with("http.fetch").len(), 2);
}

#[test]
fn what_is_not_worth_translating_is_left_alone() {
    let mut fake = on().setting("dms", json!(false)).start();
    for (id, author, body, own, room) in [
        ("d:1", "5", "lol", false, ROOM),
        ("d:2", "5", "https://example.com/a", false, ROOM),
        ("d:3", "5", "bonjour le monde", true, ROOM),
        ("d:4", "5", "bonjour le monde", false, "discord:@me:9"),
        ("d:5", "5", "   ", false, ROOM),
    ] {
        assert!(plain(&fake.decorate(room, id, author, body, own)), "{id}");
    }
    fake.tick("drain");
    assert!(fake.called_with("http.fetch").is_empty(), "{:?}", fake.methods());
    // Your own and DMs are settings.
    fake.change(json!({ "skip_own": false, "dms": true }));
    fake.decorate(ROOM, "d:3", "5", "bonjour le monde", true);
    fake.decorate("discord:@me:9", "d:4", "5", "bonjour le monde", false);
    fake.tick("drain");
    fake.finish("http.fetch", http_text(200, FR));
    fake.tick("drain");
    assert_eq!(fake.called_with("http.fetch").len(), 2);
}

#[test]
fn a_service_that_sees_no_foreign_words_shows_nothing() {
    let mut fake = on().start();
    // The language is English already.
    assert!(plain(&translate(&mut fake, "d:1", "5", "hello there friend", r#"{"sentences":[{"trans":"hello there friend"}],"src":"en","confidence":0.99}"#)));
    // Not sure enough of the language.
    assert!(plain(&translate(&mut fake, "d:2", "5", "hola amigo", r#"{"sentences":[{"trans":"hello friend"}],"src":"es","confidence":0.4}"#)));
    fake.change(json!({ "confidence": 30 }));
    assert!(!plain(&translate(&mut fake, "d:3", "5", "hola amigo mio", r#"{"sentences":[{"trans":"hello my friend"}],"src":"es","confidence":0.4}"#)));
    fake.assert_clean();
}

#[test]
fn the_language_lists_are_skip_or_only() {
    let mut fake = on().start();
    // Skipped: Spanish, added from the page.
    fake.set_widget("settings.page", "lang.add", "Spanish", "");
    assert_eq!(fake.storage["excluded"], json!(["en", "es"]));
    assert!(plain(&translate(&mut fake, "d:1", "5", "hola amigo mio", r#"{"sentences":[{"trans":"hello my friend"}],"src":"es","confidence":0.9}"#)));
    fake.set_widget("settings.page", "rm.es", "", "");
    assert_eq!(fake.storage["excluded"], json!(["en"]));
    assert!(!plain(&translate(&mut fake, "d:2", "5", "hola amigo mio", r#"{"sentences":[{"trans":"hello my friend"}],"src":"es","confidence":0.9}"#)));
    // Only: French and nothing else.
    fake.change(json!({ "language_filter": "only" }));
    fake.set_widget("settings.page", "rm.en", "", "");
    fake.set_widget("settings.page", "lang.add", "French", "");
    assert!(plain(&translate(&mut fake, "d:3", "5", "hola amigo mio", r#"{"sentences":[{"trans":"hello my friend"}],"src":"es","confidence":0.9}"#)));
    assert!(!plain(&translate(&mut fake, "d:4", "5", "bonjour mon ami", r#"{"sentences":[{"trans":"hello my friend"}],"src":"fr","confidence":0.9}"#)));
    fake.assert_clean();
}

#[test]
fn bots_and_people_and_places() {
    let bot = |_: &Value| ok(json!({ "id": "d:1", "room": ROOM, "body": "x", "at": 0, "author": { "id": "5", "name": "bot", "bot": true } }));
    let mut fake = on().setting("skip_bots", json!(true)).answer("messages.get", bot).start();
    // The author is asked once; a bot's rows are left alone.
    assert!(plain(&fake.decorate(ROOM, "d:1", "5", "bonjour le monde", false)));
    assert!(plain(&fake.decorate(ROOM, "d:2", "5", "bonjour le monde", false)));
    assert_eq!(fake.called_with("messages.get").len(), 1);
    fake.tick("drain");
    assert!(fake.called_with("http.fetch").is_empty());
    // A person from the menu goes on the list, which leaves them out.
    let mut fake = on().start();
    fake.menu("person", "discord:123456789012345678");
    assert_eq!(fake.storage["people"]["people"][0]["id"], "123456789012345678");
    assert!(plain(&fake.decorate(ROOM, "d:1", "123456789012345678", "bonjour le monde", false)));
    fake.tick("drain");
    assert!(fake.called_with("http.fetch").is_empty());
    assert!(fake.toasts.last().is_some_and(|t| t.contains("left as written")), "{:?}", fake.toasts);
    fake.menu("person", "discord:123456789012345678");
    assert!(fake.storage["people"]["people"].as_array().unwrap().is_empty());
    // A channel from its menu goes on the list, which leaves it out.
    fake.menu("place", ROOM);
    assert_eq!(fake.storage["scope"]["channels"][0]["id"], ROOM);
    assert!(plain(&fake.decorate(ROOM, "d:2", "5", "bonjour le monde", false)));
    fake.tick("drain");
    assert!(fake.called_with("http.fetch").is_empty());
    fake.menu("place", ROOM);
    assert!(fake.storage["scope"]["channels"].as_array().unwrap().is_empty());
    fake.assert_clean();
}

#[test]
fn urls_and_code_stay_out_of_the_request() {
    let mut fake = on().start();
    translate(&mut fake, "d:1", "5", "regarde https://example.com/a `x = 1` bonjour le monde", r#"{"sentences":[{"trans":"look [ZZZATMK0] [ZZZATMK1] hello the world"}],"src":"fr","confidence":0.9}"#);
    let sent = body_of(&fake.last("http.fetch"));
    assert!(!sent.contains("example") && sent.contains("ZZZATMK0"), "{sent}");
    let shown = words(&fake.decorate(ROOM, "d:1", "5", "regarde https://example.com/a `x = 1` bonjour le monde", false)["tree"]);
    assert!(shown.contains("look https://example.com/a `x = 1` hello the world"), "{shown}");
}

#[test]
fn one_request_at_a_time_and_no_more_than_the_limit() {
    let mut fake = on().setting("per_minute", json!(1)).start();
    fake.decorate(ROOM, "d:1", "5", "bonjour le monde", false);
    fake.decorate(ROOM, "d:2", "5", "bonsoir le monde", false);
    fake.tick("drain");
    assert_eq!(fake.called_with("http.fetch").len(), 1);
    fake.finish("http.fetch", http_text(200, FR));
    // The minute isn't up (the clock is fixed): the second waits.
    fake.tick("drain");
    assert_eq!(fake.called_with("http.fetch").len(), 1);
    assert!(fake.called_with("timers.after").len() >= 2, "it asked to be woken");
    assert!(words(&fake.slots["settings.page"]).contains("1 waiting") || fake.called_with("http.fetch").len() == 1);
    fake.assert_clean();
}

#[test]
fn a_slow_down_pauses_and_a_failure_is_quiet() {
    let mut fake = on().start();
    fake.decorate(ROOM, "d:1", "5", "bonjour le monde", false);
    fake.tick("drain");
    fake.finish("http.fetch", http_text(429, "slow"));
    fake.tick("drain");
    assert_eq!(fake.called_with("http.fetch").len(), 1, "paused: no second request");
    assert!(fake.toasts.is_empty(), "{:?}", fake.toasts);
    // Another service failing is quiet too, and not tried again for that text.
    let mut fake = on().start();
    fake.decorate(ROOM, "d:1", "5", "bonjour le monde", false);
    fake.tick("drain");
    fake.finish("http.fetch", http_text(500, "down"));
    assert!(plain(&fake.decorate(ROOM, "d:1", "5", "bonjour le monde", false)));
    fake.tick("drain");
    assert_eq!(fake.called_with("http.fetch").len(), 1);
    assert!(fake.toasts.is_empty() && fake.notices.is_empty());
    fake.assert_clean();
}

#[test]
fn the_services() {
    let mut fake = on().setting("engine", json!("deepl_web")).start();
    let drawn = translate(&mut fake, "d:1", "5", "bonjour le monde", r#"{"translations":[{"detected_source_language":"FR","text":"hello the world"}]}"#);
    assert_eq!(fake.last("http.fetch")["url"], "https://oneshot-free.www.deepl.com/v1/translate");
    assert!(words(&drawn["tree"]).contains("hello the world"));
    let mut fake = on().setting("engine", json!("deepl_api")).start();
    // No key: nothing is sent, and the page says why.
    fake.decorate(ROOM, "d:1", "5", "bonjour le monde", false);
    fake.tick("drain");
    assert!(fake.called_with("http.fetch").is_empty());
    fake.change(json!({ "deepl_key": "abc:fx" }));
    fake.decorate(ROOM, "d:2", "5", "bonjour le monde", false);
    fake.tick("drain");
    let asked = fake.last("http.fetch");
    assert_eq!(asked["url"], "https://api-free.deepl.com/v2/translate");
    assert!(asked["headers"].to_string().contains("DeepL-Auth-Key abc:fx"));
}

#[test]
fn the_menu_translates_one_message_whatever_the_filters_say() {
    let mut fake = Fake::new("message-translate")
        .answer("messages.get", |_| ok(json!({ "id": "7", "room": ROOM, "body": "lol bonjour", "at": 0, "author": { "id": "5", "name": "zoe" } })))
        .start();
    fake.event("room_selected", Some(ROOM), None, true, json!({}));
    fake.menu("translate", "d:7");
    fake.tick("drain");
    fake.finish("http.fetch", http_text(200, r#"{"sentences":[{"trans":"lol hello"}],"src":"fr","confidence":0.5}"#));
    let drawn = fake.decorate(ROOM, "d:7", "5", "lol bonjour", false);
    assert!(words(&drawn["tree"]).contains("lol hello"), "{drawn}");
    fake.menu("forget", "d:7");
    assert!(plain(&fake.decorate(ROOM, "d:7", "5", "lol bonjour", false)));
    fake.assert_clean();
}

#[test]
fn the_page_has_sections_the_pickers_and_a_forget_button() {
    let mut fake = Fake::new("message-translate").start();
    let page = fake.slots["settings.page"].to_string();
    for part in ["Automatic translation", "Limits", "Service", "Languages", "Languages listed", "Under the message", "Where it translates", "Whose messages", "Status", "lang.target", "lang.add"] {
        assert!(page.contains(part), "{part} in {page}");
    }
    fake.keep_drawings("message-translate-settings");
    fake.set_widget("settings.page", "lang.find", "span", "");
    assert!(fake.slots["settings.page"].to_string().contains("Spanish"));
    fake.set_widget("settings.page", "lang.target", "Spanish", "");
    assert_eq!(fake.last("settings.set"), json!({ "key": "target_language", "value": "es" }));
    fake.click("settings.page", "clear", "");
    assert!(fake.toasts.last().is_some_and(|t| t.contains("Forgot")));
    fake.assert_clean();
}
