//! Timezones in the helper: a time zone picked for someone shows beside
//! their name on their messages and on their profile, and the shared list is
//! read once and kept.
use ports_harness::{Fake, http_text, ok, words};
use serde_json::json;

const ADA: &str = "discord:175928847299117063";
const ME: &str = "discord:175928847299117999";
const BOB: &str = "discord:275928847299117063";
/// A message sent 2016-04-30 11:18:25 UTC (its id's time).
const MESSAGE: &str = "d:175928847299117063";

fn start() -> Fake {
    Fake::new("timezones")
        .answer("account.me", |_| ok(json!({ "id": ME, "name": "me" })))
        .answer("app.locale", |_| ok(json!({ "locale": "en-GB", "time_zone": "Europe/London", "utc_offset_minutes": 0 })))
        .answer("people.get", |payload| {
            let name = if payload["person"] == ADA { "Ada" } else { "Bob" };
            ok(json!({ "id": payload["person"], "name": name }))
        })
        .answer("people.friends", |_| ok(json!([{ "id": ADA, "name": "Ada", "avatar": "" }, { "id": BOB, "name": "Bob", "avatar": "" }])))
        .setting("twenty_four", json!(true))
        .start()
}

#[test]
fn a_picked_zone_shows_on_messages_and_profiles() {
    let mut fake = start();
    // The shared list is asked for at start and kept.
    let asked = fake.waiting("http.fetch");
    assert_eq!(asked[0]["url"], "https://timezone.creations.works/list");
    fake.finish("http.fetch", http_text(200, r#"{"275928847299117063":{"username":"bob","timezone":"Asia/Tokyo"}}"#));
    assert!(fake.storage["database"]["data"].as_str().unwrap().starts_with("275928847299117063:"));
    assert!(fake.slots["settings.page"].to_string().contains("1 person's time zones"));

    // Nobody's zone is known for Ada yet: her messages carry nothing.
    assert!(fake.decorate("discord:1:2", MESSAGE, ADA, "hi", false).get("author").is_none());
    // Bob's comes from the shared list: 20:18 in Tokyo when the message was sent.
    let bob = fake.decorate("discord:1:2", "d:175928847299117064", BOB, "yo", false);
    assert_eq!(bob["author"][0]["text"], "20:18 JST", "{bob}");

    // Her menu's Set local timezone opens the original's Timezones dialog; a search finds Berlin.
    fake.menu("set", ADA);
    let dialog = words(&fake.slots["dialog"]);
    assert!(dialog.contains("Timezones") && dialog.contains("Select Timezone"), "{dialog}");
    assert_eq!(fake.last("ui.open_dialog")["subject"], ADA);
    fake.set_widget("dialog", "search", "berlin", ADA);
    let tree = fake.slots["dialog"].to_string();
    assert!(tree.contains("Europe/Berlin (CE"), "{tree}");
    fake.set_widget("dialog", "zone", "Europe/Berlin (CET)", ADA);
    assert!(fake.slots["dialog"].to_string().contains("\"value\":\"Europe/Berlin (CE"));
    fake.click("dialog", "save", ADA);
    assert!(!fake.slots.contains_key("dialog"), "saving closes the picker");
    assert_eq!(fake.storage["zones"]["175928847299117063"]["zone"], "Europe/Berlin");
    assert!(fake.called_with("ui.redecorate").len() >= 1);

    let ada = fake.decorate("discord:1:2", MESSAGE, ADA, "hi", false);
    assert_eq!(ada["author"][0]["text"], "13:18 CEST", "{ada}");
    assert!(ada["author"][0]["tooltip"].as_str().unwrap().contains("Saturday 30 April 2016"), "{ada}");

    // A profile that opens gets its person's time, for them alone, ticking each minute.
    assert!(fake.slots.get("profile.section").is_none(), "nothing for everyone");
    fake.profile_open(ADA, Some("1"));
    let section = words(fake.person_slot("profile.section", ADA).expect("Ada's section"));
    assert!(section.contains(":") && section.contains("CE"), "{section}");
    assert_eq!(fake.last("timers.every")["tag"], "clock");
    fake.clear();
    fake.tick("clock");
    assert_eq!(fake.called_with("ui.set_slot").len(), 1, "drawn again each minute");
    // Someone with no timezone known gets nothing, as the original.
    fake.profile_open("42", Some("1"));
    assert!(fake.person_slot("profile.section", "42").is_none());

    // The page lists her with Change and Delete; Delete forgets her zone.
    fake.input(json!({ "kind": "widget", "slot": "settings.page", "id": "#opened", "value": "", "subject": "" }));
    let page = words(&fake.slots["settings.page"]);
    assert!(page.contains("Ada") && fake.slots["settings.page"].to_string().contains("Europe/Berlin"), "{page}");
    let captions = sections_cover_every_setting(&fake.slots["settings.page"], "timezones");
    assert_eq!(captions[..3], ["Time", "Database", "More"], "{captions:?}");
    assert!(page.contains("Set a friend's timezone"), "{page}");
    assert!(fake.slots["settings.page"].to_string().contains("\"options\":[\"Ada\",\"Bob\"]"));
    fake.keep_drawings("timezones");
    fake.click("settings.page", "forget.0", "");
    assert!(fake.storage["zones"].as_object().unwrap().is_empty());
    fake.assert_clean();
}

#[test]
fn own_messages_and_dms() {
    let mut fake = Fake::new("timezones")
        .answer("account.me", |_| ok(json!({ "id": ME, "name": "me" })))
        .answer("app.locale", |_| ok(json!({ "locale": "en-GB", "time_zone": "Europe/London" })))
        .setting("recipient_in_dms", json!(true))
        .setting("use_database", json!(false))
        .stored("zones", json!({ "175928847299117063": { "zone": "America/New_York", "name": "Ada" }, "175928847299117999": { "zone": "Europe/London", "name": "me" } }))
        .start();
    assert!(fake.waiting("http.fetch").is_empty(), "the shared list is off");
    // In a server, your own message says your own time: local.
    let mine = fake.decorate("discord:1:2", MESSAGE, ME, "hi", true);
    assert_eq!(mine["author"][0]["text"], "local");
    // In a DM, once Ada wrote, your messages say her time.
    fake.decorate("discord:@me:9", "d:175928847299117070", ADA, "hey", false);
    let mine = fake.decorate("discord:@me:9", MESSAGE, ME, "hi", true);
    assert_eq!(mine["author"][0]["text"], "7:18 AM EDT", "{mine}");
    // Times beside names can be turned off.
    fake.change(json!({ "message_time": false }));
    assert!(fake.decorate("discord:1:2", MESSAGE, ADA, "hi", false).get("author").is_none());
    fake.assert_clean();
}

/// Every manifest setting is drawn once, in a section's form under a caption,
/// and the page has no catch-all form.
fn sections_cover_every_setting(page: &serde_json::Value, port: &str) -> Vec<String> {
    let manifest: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(ports_harness::folder(port).join("yapfast-plugin.json")).unwrap()).unwrap();
    let mut keys: Vec<String> = manifest["settings"].as_array().unwrap().iter().map(|s| s["key"].as_str().unwrap().to_owned()).collect();
    let mut drawn = Vec::new();
    let mut captions = Vec::new();
    for row in page["rows"].as_array().unwrap() {
        for cell in row["cells"].as_array().unwrap() {
            match cell["kind"].as_str() {
                Some("caption") => captions.push(cell["text"].as_str().unwrap().to_owned()),
                Some("settings_form") => {
                    let options = cell["options"].as_array().unwrap();
                    assert!(!options.is_empty(), "a form of every setting: {cell}");
                    drawn.extend(options.iter().map(|key| key.as_str().unwrap().to_owned()));
                }
                _ => {}
            }
        }
    }
    let mut sorted = drawn.clone();
    sorted.sort();
    keys.sort();
    assert_eq!(sorted, keys, "each setting drawn once");
    captions
}

#[test]
fn a_zone_saved_under_the_old_account_word_moves_to_the_real_id_once() {
    let mine = "175928847299117999";
    let fake = Fake::new("timezones")
        .answer("account.me", move |_| ok(json!({ "id": mine, "name": "me" })))
        .answer("app.locale", |_| ok(json!({ "locale": "en-GB", "time_zone": "Europe/London" })))
        .setting("use_database", json!(false))
        .stored("zones", json!({ "Discord": { "zone": "America/New_York", "name": "me" }, "175928847299117063": { "zone": "Europe/London", "name": "Ada" } }))
        .start();
    let zones = fake.storage["zones"].as_object().unwrap();
    assert!(!zones.contains_key("Discord"), "{zones:?}");
    assert_eq!(zones[mine]["zone"], "America/New_York");
    assert_eq!(zones["175928847299117063"]["zone"], "Europe/London", "others stay");
    fake.assert_clean();
}
