//! Copy Emoji Markdown in the helper: a reaction's row finds its custom emoji
//! in the servers' lists, a message's row lists the emoji in its text.
use ports_harness::{Fake, ok};
use serde_json::json;

const ROOM: &str = "discord:111111111111111111:222222222222222222";

fn fake() -> ports_harness::Builder {
    Fake::new("copy-emoji-markdown")
        .answer("servers.details", |payload| {
            let emojis = match payload["server"].as_str() {
                Some("111111111111111111") => json!([
                    { "id": "1026533070955872337", "name": "blobcatcozy", "animated": false, "url": "", "available": true },
                    { "id": "1026533070955872339", "name": "dupe", "animated": false, "url": "", "available": true }
                ]),
                Some("333333333333333333") => json!([
                    { "id": "1026533070955872338", "name": "party", "animated": true, "url": "", "available": true },
                    { "id": "1026533070955872340", "name": "dupe", "animated": true, "url": "", "available": true }
                ]),
                _ => json!([]),
            };
            ok(json!({ "roles": [], "emojis": emojis, "stickers": [] }))
        })
        .answer("servers.list", |_| {
            ok(json!([
                { "id": "111111111111111111", "name": "Cozy Place", "muted": false },
                { "id": "333333333333333333", "name": "Party Hall", "muted": false }
            ]))
        })
        .answer("messages.get", |_| {
            ok(json!({ "id": "d:9", "room": ROOM, "at": 1, "author": { "id": "5", "name": "bo" },
                "body": "look <:blobcatcozy:1026533070955872337> and <a:party:1026533070955872338> 👍🏽" }))
        })
}

#[test]
fn a_reaction_is_copied_as_markdown() {
    let mut fake = fake().start();
    fake.event("room_selected", Some(ROOM), None, true, json!({ "id": ROOM, "name": "general", "network": "discord" }));
    let emoji = |name: &str, id: &str, animated: bool| json!({ "key": format!("{name}:{id}"), "id": id, "name": name, "animated": animated });
    fake.menu_with("reaction", "blobcatcozy:1026533070955872337", None, Some(emoji("blobcatcozy", "1026533070955872337", false)));
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "<:blobcatcozy:1026533070955872337>" }));
    assert!(fake.called_with("servers.list").is_empty() && fake.called_with("servers.details").is_empty(), "the id came with the menu");
    assert!(fake.toasts.iter().any(|t| t == "Success! Copied emoji markdown."), "{:?}", fake.toasts);

    // An animated one, as the input says.
    fake.menu_with("reaction", "party:1026533070955872338", None, Some(emoji("party", "1026533070955872338", true)));
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "<a:party:1026533070955872338>" }));

    // `:name:` says no id: copied by name, and said.
    fake.menu("reaction", ":nowhere:");
    assert_eq!(fake.last("clipboard.write"), json!({ "text": ":nowhere:" }));
    assert!(fake.toasts.iter().any(|t| t.contains("no ID")));

    // A standard emoji: the character, or its name.
    fake.menu("reaction", "👍");
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "👍" }));
    fake.change(json!({ "copy_unicode": false }));
    fake.menu("reaction", "👍");
    assert_eq!(fake.last("clipboard.write"), json!({ "text": ":thumbsup:" }));
    fake.assert_clean();
}

#[test]
fn a_message_lists_its_emoji() {
    // Woken by the menu: it asks which conversation is open.
    let mut fake = fake()
        .answer("rooms.selected", |_| ok(json!({ "id": ROOM, "name": "general", "network": "discord", "server": "111111111111111111" })))
        .start();
    fake.menu("message", "d:9");
    assert_eq!(fake.last("messages.get"), json!({ "room": ROOM, "message": "d:9" }));
    let shown = fake.slots["dialog"].to_string();
    assert!(shown.contains("<:blobcatcozy:1026533070955872337>") && shown.contains("<a:party:1026533070955872338>") && shown.contains("👍🏽"), "{shown}");
    fake.keep_drawings("copy-emoji-markdown");
    fake.click("dialog", "copy.0", ROOM);
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "<:blobcatcozy:1026533070955872337>" }));
    fake.click("dialog", "copy.all", ROOM);
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "<:blobcatcozy:1026533070955872337> <a:party:1026533070955872338> 👍🏽" }));

    // Links instead, and every one at once.
    fake.change(json!({ "format": "url", "size": "96", "several": "all" }));
    fake.menu("message", "d:9");
    assert_eq!(
        fake.last("clipboard.write"),
        json!({ "text": "https://cdn.discordapp.com/emojis/1026533070955872337.png?size=96\nhttps://cdn.discordapp.com/emojis/1026533070955872338.gif?size=96\n👍🏽" })
    );
    fake.assert_clean();
}

#[test]
fn the_settings_page_has_groups() {
    let mut fake = ports_harness::Fake::new("copy-emoji-markdown").start();
    fake.input(serde_json::json!({ "kind": "widget", "slot": "settings.page", "id": "#opened", "value": "", "subject": "" }));
    let page = fake.slots["settings.page"].to_string();
    for words in ["Emoji", "Messages", "copy_unicode", "settings_form"] {
        assert!(page.contains(words), "{words}: {page}");
    }
    fake.keep_drawings("copy-emoji-markdown-page");
}
