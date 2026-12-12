//! URL Highlighter in the helper: links matching a pattern get a tooltip and
//! a line under the message; the page lists patterns that can't match, tries
//! an address, and picks servers and channels from the sidebar.
use ports_harness::{Fake, ok, words};
use serde_json::json;

const SERVER: &str = "111111111111111111";
const GENERAL: &str = "discord:111111111111111111:222222222222222222";
const MEMES: &str = "discord:111111111111111111:333333333333333333";

fn nothing(decoration: &serde_json::Value) -> bool {
    decoration.as_object().is_none_or(|object| object.is_empty())
}

fn fake() -> ports_harness::Builder {
    Fake::new("url-highlighter")
        .setting("patterns", json!([
            { "kind": "domain", "pattern": "example.com", "label": "Work", "colour": "#22c55e", "on": true },
            { "kind": "glob", "pattern": "*youtu*", "label": "", "on": true },
            { "kind": "regex", "pattern": "(", "label": "Broken", "colour": "#f59e0b", "on": true },
        ]))
        .answer("rooms.list", |_| ok(json!([
            { "id": GENERAL, "name": "general", "server": SERVER, "network": "discord" },
            { "id": MEMES, "name": "memes", "server": SERVER, "network": "discord" },
            { "id": "discord:@me:9", "name": "Ada", "dm": true, "network": "discord" },
        ])))
        .answer("servers.list", |_| ok(json!([{ "id": SERVER, "name": "Fox Den", "muted": false }])))
}

#[test]
fn matching_links_are_pointed_out() {
    let mut fake = fake().start();
    let body = "docs at https://docs.example.com/guide and https://youtu.be/x, not https://other.org";
    let decoration = fake.decorate(GENERAL, "d:1", "5", body, false);
    // No line under the message by default: the links themselves are coloured.
    assert!(decoration.get("annotation").is_none(), "{decoration}");
    assert_eq!(decoration["tooltips"], json!([
        { "link": "https://docs.example.com/guide", "text": "Matches “Work”" },
        { "link": "https://youtu.be/x", "text": "Matches “youtu”" },
    ]));
    // Each link's words in its pattern's colour (the original's #eb7396 for none).
    assert_eq!(decoration["marks"][1], json!({ "text": "https://youtu.be/x", "style": "colour", "colour": "#eb7396", "tooltip": "Matches “youtu”" }));
    assert!(nothing(&fake.decorate(GENERAL, "d:2", "5", "https://other.org only", false)));
    // A masked link counts only when asked.
    assert!(nothing(&fake.decorate(GENERAL, "d:3", "5", "[read this](https://example.com/a)", false)));
    fake.change(json!({ "masked": true, "list": "card", "plain": true }));
    let decoration = fake.decorate(GENERAL, "d:3", "5", "[read this](https://example.com/a) or example.com/b", false);
    assert_eq!(decoration["tooltips"][0]["link"], "https://example.com/a");
    assert_eq!(decoration["marks"][0], json!({ "text": "example.com/b", "style": "colour", "colour": "#22c55e", "tooltip": "Matches “Work”" }));
    let card = words(&decoration["tree"]);
    assert!(card.contains("Work") && card.contains("example.com/a"), "{card}");
    fake.keep_drawings("url-highlighter");
    fake.assert_clean();
}

#[test]
fn the_page_tries_addresses_and_picks_where() {
    let mut fake = fake().start();
    let page = words(&fake.slots["settings.page"]);
    assert!(page.contains("Row 3") && page.contains("Never matches"), "{page}");
    assert!(page.contains("Fox Den") && page.contains("#general"), "{page}");
    fake.set_widget("settings.page", "probe", "music.youtube.com/watch", "");
    assert!(words(&fake.slots["settings.page"]).contains("It matches"));

    // Leave #memes out: pick it and Add.
    fake.set_widget("settings.page", "pick.channels", "#memes", "");
    fake.click("settings.page", "add.channels", "");
    assert_eq!(fake.storage["scope"]["channels"], json!([{ "id": MEMES, "name": "#memes in Fox Den" }]));
    assert!(nothing(&fake.decorate(MEMES, "d:1", "5", "https://example.com", false)));
    assert!(!nothing(&fake.decorate(GENERAL, "d:2", "5", "https://example.com", false)));
    // The listed channel's tooltip is Discord's bare channel id, not the room id.
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains(r#""tooltip":"333333333333333333""#) && !page.contains(r#""tooltip":"discord:"#), "{page}");
    fake.click("settings.page", "remove.channels.0", "");
    assert_eq!(fake.storage["scope"]["channels"], json!([]));

    // Only the server, from its menu, in the allow mode.
    fake.change(json!({ "scope": "allow" }));
    assert!(nothing(&fake.decorate(GENERAL, "d:4", "5", "https://example.com", false)));
    fake.menu("allow-server", SERVER);
    assert_eq!(fake.storage["scope"]["servers"], json!([{ "id": SERVER, "name": "Fox Den" }]));
    assert!(!nothing(&fake.decorate(GENERAL, "d:5", "5", "https://example.com", false)));
    fake.change(json!({ "dms": false }));
    assert!(nothing(&fake.decorate("discord:@me:9", "d:6", "5", "https://example.com", false)));
    // The page's Where is a segmented control writing the setting.
    fake.set_widget("settings.page", "where", "Everywhere except these", "");
    assert_eq!(fake.last("settings.set"), json!({ "key": "scope", "value": "block" }));
    fake.assert_clean();
}

#[test]
fn a_long_server_list_is_searched() {
    let rooms: Vec<serde_json::Value> = (0..70)
        .map(|n| json!({ "id": format!("discord:{}:{}", 100 + n, 900 + n), "name": "general", "server": format!("{}", 100 + n), "network": "discord" }))
        .collect();
    let servers: Vec<serde_json::Value> = (0..70).map(|n| json!({ "id": format!("{}", 100 + n), "name": format!("Server {n:02}"), "muted": false })).collect();
    let mut fake = Fake::new("url-highlighter")
        .answer("rooms.list", move |_| ok(json!(rooms.clone())))
        .answer("servers.list", move |_| ok(json!(servers.clone())))
        .start();
    let page = words(&fake.slots["settings.page"]);
    assert!(page.contains("6 more: search to find them.") && !page.contains("Server 69"), "{page}");
    fake.set_widget("settings.page", "find.servers", "server 69", "");
    fake.click("settings.page", "add.servers", "");
    assert_eq!(fake.storage["scope"]["servers"], json!([{ "id": "169", "name": "Server 69" }]));
    fake.assert_clean();
}
