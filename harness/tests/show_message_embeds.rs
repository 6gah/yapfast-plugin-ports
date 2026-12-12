//! Show Message Embeds in the helper: Show embed unfurls the links that have no
//! embed and draws them under the message; Remove embed hides the message's embeds.
use ports_harness::{Fake, message, person, words};
use serde_json::{Value, json};

const ROOM: &str = "discord:1:2";
const ID: &str = "d:123456789012345678";

fn with_links(embeds: Value) -> Fake {
    let mut view = message(ROOM, ID, person("9", "Ada", None), "look https://youtu.be/dQw4w9WgXcQ and https://plain.example/page", "look https://youtu.be/dQw4w9WgXcQ and https://plain.example/page");
    view["embeds"] = embeds;
    Fake::new("show-message-embeds")
        .answer("messages.get", move |_| ports_harness::ok(view.clone()))
        .unfurls(|url| {
            if url.contains("plain.example") {
                vec![json!({ "type": "link", "url": url, "title": "A page", "description": "What the page says", "provider": "Plain", "colour": "#336699",
                             "thumbnail": { "proxy_url": "https://images-ext-1.discordapp.net/t.png" } })]
            } else {
                vec![]
            }
        })
        .start()
}

fn plain(d: &Value) -> bool {
    d.is_null() || ["tree", "hide_embeds"].iter().all(|k| d.get(k).is_none())
}

#[test]
fn show_embed_unfurls_only_the_links_without_one() {
    let mut fake = with_links(json!([{ "url": "https://www.youtube.com/watch?v=dQw4w9WgXcQ", "title": "A video" }]));
    assert!(plain(&fake.decorate(ROOM, ID, "9", "x", false)));
    fake.menu_with("sme-show", ID, Some(ROOM), None);
    fake.settle();
    let asked = fake.called_with("discord.unfurl");
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0]["urls"], json!(["https://plain.example/page"]), "the YouTube link already has its embed");
    let drawn = fake.decorate(ROOM, ID, "9", "x", false);
    let text = words(&drawn["tree"]);
    assert!(text.contains("A page") && text.contains("What the page says") && text.contains("Plain"), "{text}");
    assert_eq!(drawn["tree"]["rows"][0]["colour"], "#336699", "{drawn}");
    assert!(drawn.get("hide_embeds").is_none());
    assert!(fake.methods().contains(&"ui.redecorate".to_owned()));
    fake.assert_clean();
}

#[test]
fn the_pictures_setting_and_the_host_check_for_pictures() {
    let mut fake = with_links(json!([]));
    fake.menu_with("sme-show", ID, Some(ROOM), None);
    fake.settle();
    let with = serde_json::to_string(&fake.decorate(ROOM, ID, "9", "x", false)).unwrap();
    assert!(with.contains("images-ext-1.discordapp.net"), "{with}");
    fake.change(json!({ "pictures": false }));
    let without = serde_json::to_string(&fake.decorate(ROOM, ID, "9", "x", false)).unwrap();
    assert!(!without.contains("images-ext-1"), "{without}");
    fake.assert_clean();
}

#[test]
fn max_links_limits_the_lookup() {
    let mut fake = with_links(json!([]));
    fake.change(json!({ "max_links": 1 }));
    fake.menu_with("sme-show", ID, Some(ROOM), None);
    fake.settle();
    assert_eq!(fake.called_with("discord.unfurl")[0]["urls"].as_array().unwrap().len(), 1);
}

#[test]
fn remove_embed_hides_for_this_person_and_show_brings_it_back() {
    let mut fake = with_links(json!([]));
    fake.menu_with("sme-show", ID, Some(ROOM), None);
    fake.settle();
    fake.menu_with("sme-remove", ID, Some(ROOM), None);
    let hidden = fake.decorate(ROOM, ID, "9", "x", false);
    assert_eq!(hidden["hide_embeds"], true, "{hidden}");
    assert!(hidden.get("tree").is_none(), "what was shown goes too");
    fake.menu_with("sme-show", ID, Some(ROOM), None);
    fake.settle();
    let back = fake.decorate(ROOM, ID, "9", "x", false);
    assert!(back.get("hide_embeds").is_none() && back.get("tree").is_some(), "{back}");
    fake.assert_clean();
}

#[test]
fn a_message_with_every_embed_or_no_embed_found_says_so_quietly() {
    let mut fake = with_links(json!([{ "url": "https://www.youtube.com/watch?v=dQw4w9WgXcQ" }, { "url": "https://plain.example/page" }]));
    fake.menu_with("sme-show", ID, Some(ROOM), None);
    fake.settle();
    assert!(fake.called_with("discord.unfurl").is_empty());
    assert!(plain(&fake.decorate(ROOM, ID, "9", "x", false)));
    assert!(fake.methods().contains(&"ui.toast".to_owned()));
    // Discord gives no embed for the link: a toast, nothing drawn.
    let mut none = Fake::new("show-message-embeds")
        .answer("messages.get", |_| ports_harness::ok(message(ROOM, ID, person("9", "Ada", None), "https://plain.example/", "https://plain.example/")))
        .unfurls(|_| vec![])
        .start();
    none.menu_with("sme-show", ID, Some(ROOM), None);
    none.settle();
    assert!(plain(&none.decorate(ROOM, ID, "9", "x", false)));
    assert!(none.methods().contains(&"ui.toast".to_owned()));
    none.assert_clean();
}

#[test]
fn the_failure_toast_can_be_turned_off() {
    let mut fake = Fake::new("show-message-embeds")
        .setting("failure_toast", json!(false))
        .answer("messages.get", |_| ports_harness::ok(message(ROOM, ID, person("9", "Ada", None), "https://plain.example/", "https://plain.example/")))
        .unfurls(|_| vec![])
        .start();
    fake.menu_with("sme-show", ID, Some(ROOM), None);
    fake.settle();
    assert!(!fake.methods().contains(&"ui.toast".to_owned()));
    fake.assert_clean();
}

#[test]
fn a_failed_read_is_quiet_and_start_up_needs_no_settings() {
    let mut fake = Fake::new("show-message-embeds").answer("messages.get", |_| ports_harness::denied("no")).start();
    fake.menu_with("sme-show", ID, Some(ROOM), None);
    fake.settle();
    assert!(plain(&fake.decorate(ROOM, ID, "9", "x", false)));
    fake.assert_clean();
}

#[test]
fn drawn_for_the_screenshots() {
    let mut fake = with_links(json!([]));
    fake.menu_with("sme-show", ID, Some(ROOM), None);
    fake.settle();
    fake.decorate(ROOM, ID, "9", "look", false);
    fake.assert_clean();
    fake.keep_drawings("show-message-embeds");
}

#[test]
fn remove_embed_on_a_message_without_embeds_says_so_and_hides_nothing() {
    let mut fake = with_links(json!([]));
    fake.menu_with("sme-remove", ID, Some(ROOM), None);
    fake.settle();
    assert_eq!(fake.called_with("messages.get").len(), 1);
    assert!(fake.methods().contains(&"ui.toast".to_owned()));
    assert!(plain(&fake.decorate(ROOM, ID, "9", "x", false)), "nothing to hide");
    fake.assert_clean();
}

#[test]
fn remove_embed_on_a_message_with_embeds_hides_them_quietly() {
    let mut fake = with_links(json!([{ "url": "https://www.youtube.com/watch?v=dQw4w9WgXcQ" }]));
    fake.menu_with("sme-remove", ID, Some(ROOM), None);
    fake.settle();
    assert!(!fake.methods().contains(&"ui.toast".to_owned()));
    assert_eq!(fake.decorate(ROOM, ID, "9", "x", false)["hide_embeds"], true);
    fake.assert_clean();
}
