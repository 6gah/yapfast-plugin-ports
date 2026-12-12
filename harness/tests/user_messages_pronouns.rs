//! User Messages Pronouns in the helper: Discord's pronouns from profiles,
//! PronounDB's in batches, beside names and on profile cards.
use ports_harness::{Fake, http_text, ok};
use serde_json::{Value, json};

const ADA: &str = "111111111111111111";
const BOB: &str = "222222222222222222";

fn fake() -> Fake {
    Fake::new("user-messages-pronouns")
        .answer("people.profile", |payload| {
            let pronouns = if payload["person"] == ADA { json!("She/Her") } else { Value::Null };
            ok(json!({ "id": payload["person"], "name": "x", "username": "x", "created_ms": 1, "pronouns": pronouns,
                "role_names": [], "mutual_servers": [], "mutual_friends": [], "connections": [], "activities": [] }))
        })
        .answer("messages.get", |payload| {
            let author = payload["message"].as_str().unwrap_or_default().split('.').next().unwrap_or_default().to_owned();
            ok(json!({ "id": payload["message"], "author": { "id": author } }))
        })
        .answer("people.get", |payload| ok(json!({ "id": payload["person"], "name": "x", "bot": false })))
        .start()
}

/// One row of `author`'s (the message id is `<author>.<n>`): the first draw asks for
/// the profile, the next ones show it.
fn row(fake: &mut Fake, room: &str, n: u32, author: &str, own: bool) -> Value {
    let id = format!("{author}.{n}");
    fake.decorate(room, &id, author, "hi", own);
    fake.decorate(room, &id, author, "hi", own);
    fake.decorate(room, &id, author, "hi", own)
}

#[test]
fn discord_pronouns_beside_names() {
    let mut fake = fake();
    // The page: the manifest's form in two groups, the format first.
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("\"Pronouns\"") && page.contains("\"Where they show\"") && page.find("\"format\"") < page.find("\"self\""), "{page}");
    let first = format!("{ADA}.1");
    assert!(fake.decorate("discord:1001:2001", &first, ADA, "hi", false)["author"].is_null(), "not known yet");
    assert_eq!(fake.last("people.profile"), json!({ "person": ADA, "server": "1001" }));
    let ada = row(&mut fake, "discord:1001:2001", 2, ADA, false);
    assert_eq!(ada["author"], json!([{ "text": "she/her", "tone": "muted", "tooltip": "Pronouns" }]));
    // Paced: Bob's read waits for the pump timer, one profile at a time.
    row(&mut fake, "discord:1001:2001", 3, BOB, false);
    assert_eq!(fake.called_with("people.profile").len(), 1, "one read until the timer");
    fake.tick("pump");
    assert_eq!(fake.last("people.profile"), json!({ "person": BOB, "server": "1001" }));
    assert_eq!(fake.called_with("people.profile").len(), 2, "two authors, two reads spaced by the timer");
    assert!(row(&mut fake, "discord:1001:2001", 4, BOB, false)["author"].is_null(), "Bob set none");
    fake.tick("pump");
    let dm = format!("{ADA}.5");
    fake.decorate("discord:@me:5", &dm, ADA, "hi", false);
    assert_eq!(fake.decorate("discord:@me:5", &dm, ADA, "hi", false)["author"][0]["text"], "she/her", "a DM asks without a server");
    assert_eq!(fake.last("people.profile"), json!({ "person": ADA }));
    fake.keep_drawings("user-messages-pronouns");

    fake.change(json!({ "format": "capitalized", "self": false }));
    assert_eq!(row(&mut fake, "discord:1001:2001", 6, ADA, false)["author"][0]["text"], "She/Her");
    assert!(row(&mut fake, "discord:1001:2001", 7, ADA, true)["author"].is_null(), "not your own");
    // Discord's own pronouns are already on the card.
    assert!(fake.identity(ADA, Some("1001"), "Ada").is_null());
    assert!(fake.called_with("http.fetch").is_empty(), "nothing goes to PronounDB unless it is chosen");
    // A decoration of someone known asks Yapfast nothing, not even the time.
    fake.clear();
    fake.decorate("discord:1001:2001", &format!("{ADA}.6"), ADA, "hi", false);
    assert!(fake.methods().is_empty(), "{:?}", fake.methods());
    fake.assert_clean();
}

#[test]
fn pronoundb_when_chosen() {
    let mut fake = fake();
    fake.change(json!({ "source": "prefer_pdb" }));
    row(&mut fake, "discord:1001:2001", 1, ADA, false);
    row(&mut fake, "discord:1001:2001", 2, BOB, false);
    assert_eq!(row(&mut fake, "discord:1001:2001", 3, ADA, false)["author"][0]["text"], "she/her", "Discord's until PronounDB answers");
    fake.tick("pronoundb");
    let asked = fake.waiting("http.fetch");
    assert_eq!(asked.len(), 1, "one request for everyone on screen");
    let url = asked[0]["url"].as_str().unwrap();
    assert_eq!(url, format!("https://pronoundb.org/api/v2/lookup?platform=discord&ids={ADA},{BOB}"));
    fake.finish("http.fetch", http_text(200, &format!(r#"{{"{ADA}":{{"sets":{{"en":["they"]}}}},"{BOB}":{{"sets":{{"en":["he","they"]}}}}}}"#)));
    let ada = row(&mut fake, "discord:1001:2001", 4, ADA, false);
    assert_eq!(ada["author"][0]["text"], "they/them");
    assert!(ada["author"][0]["tooltip"].as_str().unwrap().contains("PronounDB"));
    assert_eq!(row(&mut fake, "discord:1001:2001", 5, BOB, false)["author"][0]["text"], "he/they");
    assert_eq!(fake.identity(BOB, Some("1001"), "Bob"), json!({ "pronouns": "he/they" }));
    // Yapfast's card already has Discord's; this switch is only for PronounDB's.
    fake.change(json!({ "profile": false }));
    assert!(fake.identity(BOB, Some("1001"), "Bob").is_null());
    assert_eq!(row(&mut fake, "discord:1001:2001", 6, BOB, false)["author"][0]["text"], "he/they", "chat unchanged");
    fake.assert_clean();
}
