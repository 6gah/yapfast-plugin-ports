//! UserPFP in the helper: the database is fetched once and avatars answered,
//! and Set avatar keeps one of your own.
use ports_harness::{Fake, http_text};
use serde_json::json;

const ADA: &str = "559426966151757824";
const BOB: &str = "659426966151757824";

fn database() -> String {
    format!(r#"{{"avatars":{{"{ADA}":"https://raw.githubusercontent.com/UserPFP/img/main/Avatars/5/{ADA}.gif","{BOB}":"https://elsewhere.test/bob.png"}}}}"#)
}

#[test]
fn the_database_gives_avatars_after_it_arrives() {
    let mut fake = Fake::new("userpfp").start();
    assert!(fake.identity(&format!("discord:{ADA}"), None, "ada").is_null());
    assert_eq!(fake.last("http.fetch")["url"], "https://userpfp.github.io/UserPFP/source/data.json");
    fake.finish("http.fetch", http_text(200, &database()));
    assert!(fake.methods().contains(&"identity.refresh".to_owned()));
    let ada = fake.identity(&format!("discord:{ADA}"), None, "ada");
    assert_eq!(ada["avatar"], format!("https://raw.githubusercontent.com/UserPFP/img/main/Avatars/5/{ADA}.gif"), "{ada}");
    assert_eq!(fake.identity(&format!("discord:{BOB}"), None, "bob")["avatar"], "https://elsewhere.test/bob.png");
    assert!(fake.identity("discord:759426966151757824", None, "cy").is_null());
    assert_eq!(fake.called_with("http.fetch").len(), 1, "fetched once");
    fake.assert_clean();
}

#[test]
fn own_list_wins_and_the_database_can_be_off() {
    let mut fake = Fake::new("userpfp")
        .setting("database", json!(false))
        .setting("mine", json!([{ "person": ADA, "url": "https://me.test/ada.webp" }, { "person": BOB, "url": "http://bad.test/x.png" }]))
        .start();
    assert_eq!(fake.identity(&format!("discord:{ADA}"), None, "ada")["avatar"], "https://me.test/ada.webp");
    assert!(fake.identity(&format!("discord:{BOB}"), None, "bob").is_null());
    assert!(fake.called_with("http.fetch").is_empty());
    // The old typed list moved once into your avatars, listed on the page.
    assert_eq!(fake.storage["local"][ADA], "https://me.test/ada.webp");
    assert!(fake.storage["local"].get(BOB).is_none(), "not https: dropped");
    assert_eq!(fake.storage["avatars"]["people"][0]["id"], ADA);
}

#[test]
fn set_avatar_from_their_menu() {
    let mut fake = Fake::new("userpfp").setting("database", json!(false)).start();
    fake.menu("set", ADA);
    assert!(ports_harness::words(&fake.slots["dialog"]).contains("Custom Avatar"));
    fake.set_widget("dialog", "url", "https://me.test/ada.gif", "");
    fake.keep_drawings("userpfp");
    fake.click("dialog", "save", "");
    assert_eq!(fake.storage["local"][ADA], "https://me.test/ada.gif");
    assert_eq!(fake.identity(&format!("discord:{ADA}"), None, "ada")["avatar"], "https://me.test/ada.gif");
    assert_eq!(fake.storage["avatars"]["people"][0]["id"], ADA, "listed on the page once saved");
    fake.assert_clean();
}

#[test]
fn the_page_has_the_about_buttons_and_picks_people_by_name() {
    let mut fake = Fake::new("userpfp")
        .setting("database", json!(false))
        .answer("people.friends", |_| ports_harness::ok(json!([{ "id": BOB, "name": "bob", "display_name": "Bob", "avatar": "https://cdn.discordapp.com/avatars/b.png" }])))
        .start();
    fake.input(json!({ "kind": "widget", "slot": "settings.page", "id": "#opened", "value": "", "subject": "" }));
    let page = ports_harness::words(&fake.slots["settings.page"]);
    assert!(page.contains("local only") && page.contains("Join UserPFP server") && page.contains("Avatars of your own") && page.contains("Set an avatar for"), "{page}");
    assert!(!fake.slots["settings.page"].to_string().contains(r#""mine""#), "the old list isn't drawn");
    fake.click("settings.page", "join", "");
    assert_eq!(fake.last("open.url"), json!({ "url": "https://discord.gg/userpfp-1129784704267210844" }));
    // Picking Bob opens the Custom Avatar window; saved, he is listed.
    fake.set_widget("settings.page", "avatars.pick", "Bob", "");
    fake.click("settings.page", "avatars.add", "");
    assert!(ports_harness::words(&fake.slots["dialog"]).contains("Custom Avatar"));
    assert!(fake.storage["avatars"]["people"].as_array().unwrap().is_empty(), "not listed before Save");
    fake.set_widget("dialog", "url", "https://me.test/bob.png", "");
    fake.click("dialog", "save", "");
    assert_eq!(fake.storage["local"][BOB], "https://me.test/bob.png");
    assert_eq!(fake.storage["avatars"]["people"][0]["name"], "Bob");
    fake.keep_drawings("userpfp-page");
    // Remove takes the avatar away.
    fake.click("settings.page", "avatars.remove.0", "");
    assert!(fake.storage["local"].get(BOB).is_none());
    assert!(fake.identity(&format!("discord:{BOB}"), None, "bob").is_null());
    fake.assert_clean();
}
