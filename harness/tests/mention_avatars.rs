//! Mention Avatars in the helper: the ids of who a message mentions come from
//! its `body_raw`, their avatars from `people.get`, and each goes beside its
//! mention; people without a picture get nothing or Discord's default one.
use ports_harness::{Fake, message, ok, pending, person};
use serde_json::json;

const ADA: &str = "111111111111111111";
const BO: &str = "222222222222222222";
const ME: &str = "333333333333333333";
const ROOM: &str = "discord:444444444444444444:555555555555555555";
const ADA_PICTURE: &str = "https://cdn.discordapp.com/avatars/111111111111111111/abc.png?size=128";

fn fake() -> ports_harness::Builder {
    Fake::new("mention-avatars")
        .answer("account.me", |_| ok(person(ME, "me", Some("https://cdn.discordapp.com/avatars/333333333333333333/mine.png?size=128"))))
        .answer("people.get", |payload| match payload["person"].as_str() {
            Some(ADA) => ok(person(ADA, "Ada", Some(ADA_PICTURE))),
            Some(BO) => ok(json!({ "id": BO, "name": "bo", "display_name": "Bo Peep" })),
            Some(ME) => ok(person(ME, "me", Some("https://cdn.discordapp.com/avatars/333333333333333333/mine.png?size=128"))),
            _ => ports_harness::denied("nobody"),
        })
}

fn said(id: &str, body: &str, raw: &str) -> serde_json::Value {
    message(ROOM, id, person(ADA, "Ada", Some(ADA_PICTURE)), body, raw)
}

#[test]
fn avatars_sit_beside_mentions() {
    let mut fake = fake().start();
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("\"The avatar\"") && page.contains("\"Whose mentions\"") && page.contains("own_messages"), "{page}");
    assert!(page.contains("\"segmented\"") && page.contains("Before the name"), "{page}");
    let raw = format!("hey <@{ADA}> and <@{BO}>, ask <@!{ME}>");
    fake.event("message_create", Some(ROOM), Some(BO), false, said("d:1", "hey @Ada and @Bo Peep, ask @me", &raw));
    // Someone whose picture is known already (the author, the account) isn't
    // asked about; anyone else is, once, by the id the raw text names.
    let asked: Vec<_> = fake.called_with("people.get").iter().map(|payload| payload["person"].as_str().unwrap().to_owned()).collect();
    assert_eq!(asked, [BO]);
    let decoration = fake.decorate(ROOM, "d:1", "9", "hey @Ada and @Bo Peep, ask @me", false);
    let pictures = decoration["pictures"].as_array().expect("pictures");
    assert_eq!(pictures.len(), 2, "Bo has no picture: {decoration}");
    assert_eq!(pictures[0], json!({ "src": "https://cdn.discordapp.com/avatars/111111111111111111/abc.png?size=32", "mention": ADA, "round": true, "tooltip": "Ada" }));
    assert_eq!(pictures[1]["mention"], ME);
    assert!(fake.decorate(ROOM, "d:2", "9", "no mentions", false).is_null());
    fake.keep_drawings("mention-avatars");

    // Discord's default avatar for someone Yapfast has no picture of, after the name.
    fake.change(json!({ "fallback": "default", "position": "after", "own": false }));
    let decoration = fake.decorate(ROOM, "d:1", "9", "hey @Ada and @Bo Peep, ask @me", false);
    let pictures = decoration["pictures"].as_array().expect("pictures");
    assert_eq!(pictures.len(), 2, "{decoration}");
    assert_eq!(pictures[1]["mention"], BO);
    assert_eq!(pictures[1]["tooltip"], "Bo Peep");
    assert_eq!(pictures[1]["after"], true);
    assert!(pictures[1]["src"].as_str().unwrap().starts_with("https://cdn.discordapp.com/embed/avatars/"));
    assert_eq!(fake.called_with("people.get").len(), 1, "nobody is asked twice");
    fake.assert_clean();
}

#[test]
fn a_row_the_plugin_never_saw_is_read_from_its_discord_text_and_late_answers_redecorate() {
    let mut fake = Fake::new("mention-avatars")
        .answer("account.me", |_| ok(person(ME, "me", None)))
        .answer("people.get", |_| pending("later"))
        .start();
    // A row from before the plugin ran: the request carries Discord's text.
    let request = json!({ "room": ROOM, "message": "d:5", "author": BO, "author_name": "bo", "body": "@Ada hi",
        "body_raw": format!("<@{ADA}> hi"), "own": false, "pinned": false, "stickers": [] });
    assert!(fake.decorate_request(request.clone()).is_null());
    assert!(fake.called_with("messages.get").is_empty(), "the row says what it mentions");
    assert_eq!(fake.last("people.get"), json!({ "person": ADA }));
    fake.finish("people.get", ok(person(ADA, "Ada", Some(ADA_PICTURE))));
    assert_eq!(fake.called_with("ui.redecorate").len(), 1);
    let again = fake.decorate_request(request);
    assert_eq!(again["pictures"][0]["mention"], ADA);
    fake.assert_clean();
}

#[test]
fn bots_and_edits() {
    let mut fake = fake().setting("bots", json!(false)).start();
    let raw = format!("<@{ADA}>");
    fake.event("message_create", Some(ROOM), Some(BO), false, said("d:1", "@Ada", &raw));
    assert!(fake.decorate(ROOM, "d:1", BO, "@Ada", false)["pictures"].is_array());
    // An edit that mentions someone else is read again, and the row redrawn.
    fake.clear();
    fake.event("message_update", Some(ROOM), Some(BO), false, said("d:1", "@Bo Peep", &format!("<@{BO}>")));
    assert_eq!(fake.called_with("ui.redecorate").len(), 1);
    assert!(fake.decorate(ROOM, "d:1", BO, "@Bo Peep", false).is_null(), "Bo has no picture");
    fake.assert_clean();
}

#[test]
fn the_page_writes_its_segmented_choices() {
    let mut fake = fake().start();
    fake.set_widget("settings.page", "seg.position", "After the name", "");
    assert_eq!(fake.last("settings.set"), json!({ "key": "position", "value": "after" }));
    assert!(fake.slots["settings.page"].to_string().contains("\"value\":\"After the name\""));
}
