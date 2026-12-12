//! Steam Workshop Embed in the helper: an item's page is asked for once, then
//! a card is drawn under the message; every setting changes the card.
use ports_harness::{Fake, http_text, words};
use serde_json::json;

const ROOM: &str = "discord:1:2";
const LINK: &str = "https://steamcommunity.com/sharedfiles/filedetails/?id=463939057";

const ANSWER: &str = r##"{"embed":{"title":"ace","author":{"name":"acemod","url":"https://steamcommunity.com/id/acemod/"},"color":10743164,
"description":"# Advanced Combat Environment 3 (ACE3)\r\nA realism mod with a very long description that goes on and on past the limit.",
"fields":[{"name":"Subscriptions","value":"1475499","inline":true},{"name":"Favorites","value":"45488","inline":true},{"name":"Followers","value":"0","inline":true},{"name":"Tags","value":"Mod, Content Review, x64","inline":false}],
"thumbnail":{"url":"https://images.steamusercontent.com/ugc/964230428541162652/F7DC4A5DD2A4896E2D572D7E9E085489426FC64B/"},"footer":{"text":"Last Updated"},"timestamp":"2026-11-28T09:11:44.000Z","type":"rich","url":"https://steamcommunity.com/sharedfiles/filedetails/?id=463939057"}}"##;
const SERVICE: &str = "https://doggybootsy.com/api/v1/plugins/SteamWorkshopEmbedder/463939057";

fn loaded(settings: &[(&str, serde_json::Value)]) -> (Fake, serde_json::Value) {
    let mut fake = Fake::new("steam-workshop-embed");
    for (key, value) in settings {
        fake = fake.setting(key, value.clone());
    }
    let mut fake = fake.start();
    let body = format!("look {LINK}");
    assert!(fake.decorate(ROOM, "d:1", "9", &body, false).get("tree").is_none(), "nothing until the page is in");
    fake.finish("http.fetch", http_text(200, ANSWER));
    let card = fake.decorate(ROOM, "d:1", "9", &body, false);
    (fake, card)
}

#[test]
fn a_link_is_asked_about_once_and_then_drawn() {
    let (mut fake, card) = loaded(&[]);
    assert_eq!(fake.called_with("http.fetch").len(), 1);
    assert_eq!(fake.last("http.fetch")["url"], SERVICE, "the original's own service, the item's number in place of %c");
    assert!(fake.methods().contains(&"ui.redecorate".to_owned()));
    let shown = words(&card["tree"]);
    for wanted in ["acemod", "ace", "Advanced Combat", "Subscriptions", "1475499", "Favorites", "Followers", "Tags", "Mod, Content Review, x64", "Last Updated"] {
        assert!(shown.contains(wanted), "{wanted}: {shown}");
    }
    assert!(!shown.contains("Open in Steam"), "off by default: {shown}");
    assert!(card["tree"].to_string().contains("#a3ed7c"), "the embed's colour: {card}");
    assert!(card["tree"].to_string().contains("https://images.steamusercontent.com/ugc/964230428541162652/"), "{card}");
    assert!(card.get("hide_embeds").is_none(), "Discord's own preview stays by default");
    // Drawn again from what is kept: no second request.
    fake.decorate(ROOM, "d:2", "9", LINK, false);
    assert_eq!(fake.called_with("http.fetch").len(), 1);
    fake.keep_drawings("steam-workshop-embed");
    fake.assert_clean();
}

#[test]
fn the_buttons_open_the_item() {
    let (mut fake, _) = loaded(&[("button_steam", json!(true))]);
    fake.click("message", "web.463939057", "d:1");
    assert_eq!(fake.last("open.url"), json!({ "url": LINK }));
    fake.click("message", "steam.463939057", "d:1");
    assert_eq!(fake.last("open.url"), json!({ "url": "steam://url/CommunityFilePage/463939057" }));
    let card = fake.decorate(ROOM, "d:1", "9", LINK, false);
    assert!(words(&card["tree"]).contains("Open in Steam"));
    fake.click("message", "web.not-a-number", "d:1");
    fake.assert_clean();
}

#[test]
fn every_setting_changes_the_card() {
    let (mut fake, _) = loaded(&[]);
    let shown = |fake: &mut Fake| fake.decorate(ROOM, "d:1", "9", LINK, false);
    for (key, gone) in [("show_author", "acemod"), ("show_fields", "Subscriptions"), ("show_footer", "Last Updated"), ("description", "Advanced Combat")] {
        fake.change(json!({ key: false }));
        let card = shown(&mut fake);
        assert!(!words(&card["tree"]).contains(gone), "{key}: {card}");
        fake.change(json!({ key: true }));
        assert!(words(&shown(&mut fake)["tree"]).contains(gone), "{key} back on");
    }
    fake.change(json!({ "picture": false }));
    assert!(!shown(&mut fake).to_string().contains("steamusercontent"));
    fake.change(json!({ "picture": true, "description_length": 40 }));
    let card = shown(&mut fake);
    assert!(words(&card["tree"]).contains('…') && !words(&card["tree"]).contains("past the limit"), "{card}");
    fake.change(json!({ "url": "https://doggybootsy.com/other/%c" }));
    fake.decorate(ROOM, "d:9", "9", "https://steamcommunity.com/sharedfiles/filedetails/?id=5", false);
    assert_eq!(fake.last("http.fetch")["url"], "https://doggybootsy.com/other/5", "the address is a setting");
    fake.change(json!({ "hide_discord": true }));
    assert_eq!(shown(&mut fake)["hide_embeds"], true);
    fake.assert_clean();
}

#[test]
fn which_messages_and_links_count() {
    let mut fake = Fake::new("steam-workshop-embed").start();
    // Not a workshop link, a link in code, a suppressed link, a bare steam link: nothing is asked.
    for body in ["no links", "https://steamcommunity.com/app/10", &format!("`{LINK}`"), &format!("<{LINK}>"), "steam://url/CommunityFilePage/5"] {
        assert!(fake.decorate(ROOM, "d:1", "9", body, false).get("tree").is_none(), "{body}");
    }
    assert!(fake.called_with("http.fetch").is_empty());
    fake.decorate(ROOM, "d:3", "9", "<steam://url/CommunityFilePage/777>", false);
    assert!(fake.last("http.fetch")["url"].as_str().unwrap().ends_with("/777"));
    fake.change(json!({ "steam_links": false }));
    let before = fake.called_with("http.fetch").len();
    fake.decorate(ROOM, "d:4", "9", "<steam://url/CommunityFilePage/888>", false);
    assert_eq!(fake.called_with("http.fetch").len(), before, "steam:// links off");
    // Own messages.
    fake.change(json!({ "own": false }));
    fake.decorate(ROOM, "d:5", "9", &format!("{LINK}"), true);
    assert_eq!(fake.called_with("http.fetch").len(), before);
    // The most items under one message.
    fake.change(json!({ "most": 1 }));
    fake.decorate(ROOM, "d:6", "9", "https://steamcommunity.com/sharedfiles/filedetails/?id=11 https://steamcommunity.com/sharedfiles/filedetails/?id=12", false);
    let urls: Vec<_> = fake.called_with("http.fetch").iter().map(|r| r["url"].as_str().unwrap().to_owned()).collect();
    assert!(urls.iter().any(|u| u.ends_with("/11")) && !urls.iter().any(|u| u.ends_with("/12")), "{urls:?}");
}

#[test]
fn a_failed_or_empty_page_draws_nothing_and_is_quiet() {
    let mut fake = Fake::new("steam-workshop-embed").start();
    fake.decorate(ROOM, "d:1", "9", LINK, false);
    fake.finish("http.fetch", http_text(500, "oops"));
    assert!(fake.decorate(ROOM, "d:1", "9", LINK, false).get("tree").is_none());
    assert_eq!(fake.called_with("http.fetch").len(), 1, "not asked again at once");
    let mut other = Fake::new("steam-workshop-embed").start();
    other.decorate(ROOM, "d:1", "9", LINK, false);
    other.finish("http.fetch", http_text(200, r#"{"error":"not found"}"#));
    assert!(other.decorate(ROOM, "d:1", "9", LINK, false).get("tree").is_none(), "an item the service has no embed for");
    fake.assert_clean();
    other.assert_clean();
}

#[test]
fn the_page_draws_its_groups() {
    let fake = Fake::new("steam-workshop-embed").start();
    let page = fake.slots["settings.page"].to_string();
    for key in ["Service", "Which links", "What a card shows", "hide_discord", "cache_minutes", "show_fields", "\"url\""] {
        assert!(page.contains(key), "{key}: {page}");
    }
}
