//! Show Connections in the helper: a profile's linked accounts as their
//! services' logos, read when the setting says, filtered, pressed to open or
//! copy, with a GitHub account's organisations.
use ports_harness::{Fake, base64, ok, tree_fits, words};
use serde_json::{Value, json};
use std::{cell::RefCell, rc::Rc};

const ADA: &str = "discord:175928847299117063";

fn github_orgs(status: u16, body: &Value) -> Value {
    let text = body.to_string();
    ok(json!({ "status": status, "headers": [["content-type", "application/json"]], "url": "https://api.github.com/",
        "bytes": text.len(), "body_base64": base64(text.as_bytes()) }))
}

fn profile() -> Value {
    ok(json!({ "id": "175928847299117063", "name": "Ada", "username": "ada", "created_ms": 0, "connections": [
        { "kind": "steam", "name": "ada_s", "verified": true },
        { "kind": "github", "name": "ada-l", "verified": false, "url": "https://github.com/ada-l" },
        { "kind": "twitter", "name": "@ada", "verified": false, "url": "https://x.com/ada" },
        { "kind": "domain", "name": "ada.example", "verified": true, "url": "https://ada.example" },
        { "kind": "mastodon", "name": "ada@social.example", "verified": false }
    ] }))
}

fn fake(settings: &[(&str, Value)]) -> Fake {
    let mut builder = Fake::new("show-connections").answer("people.profile", |_| profile()).answer("http.fetch", |request| {
        assert!(request["url"].as_str().unwrap().starts_with("https://api.github.com/users/ada-l/orgs"));
        github_orgs(200, &json!([{ "login": "analytical" }, { "login": "difference" }]))
    });
    for (key, value) in settings {
        builder = builder.setting(key, value.clone());
    }
    builder.start()
}

fn drawn(fake: &Fake) -> Value {
    let tree = fake.person_slot("profile.section", ADA).expect("a section for Ada").clone();
    tree_fits(&tree).unwrap_or_else(|why| panic!("{why}: {tree}"));
    tree
}

fn drawn_for(fake: &Fake, person: &str) -> Value {
    fake.person_slot("profile.section", person).unwrap_or_else(|| panic!("a section for {person}")).clone()
}

/// The logo cells in order: pictures, and the chain glyph of a service with no picture.
fn images(tree: &Value) -> Vec<Value> {
    let mut found = Vec::new();
    fn walk(value: &Value, found: &mut Vec<Value>) {
        match value {
            Value::Object(map) => {
                let chain = map.get("kind").is_some_and(|kind| kind == "button") && map.get("icon").is_some_and(|icon| icon == "chain");
                if chain || map.get("kind").is_some_and(|kind| kind == "image") {
                    found.push(value.clone());
                }
                map.values().for_each(|inner| walk(inner, found));
            }
            Value::Array(items) => items.iter().for_each(|item| walk(item, found)),
            _ => {}
        }
    }
    walk(tree, &mut found);
    found
}

#[test]
fn starts_with_no_settings_and_draws_nothing_for_everyone() {
    let fake = fake(&[]);
    assert!(fake.slots.get("profile.section").is_none());
    let page = fake.slots["settings.page"].to_string();
    for key in ["section", "layout", "icon_size", "service_mode", "services", "show_github_orgs"] {
        assert!(page.contains(key), "{key}: {page}");
    }
    fake.assert_clean();
}

/// The same, with `app.theme_mode` answering what `mode` holds.
fn themed(settings: &[(&str, Value)], mode: &Rc<RefCell<String>>) -> Fake {
    let mode = mode.clone();
    let mut builder = Fake::new("show-connections")
        .answer("people.profile", |_| profile())
        .answer("app.theme_mode", move |_| ok(json!({ "version": "0.0.0", "locale": "en-GB", "theme_mode": mode.borrow().as_str() })))
        .answer("http.fetch", |_| github_orgs(200, &json!([])));
    for (key, value) in settings {
        builder = builder.setting(key, value.clone());
    }
    builder.start()
}

/// The pressable chain glyph that stands for a service with no logo of its own.
fn glyphs(tree: &Value) -> Vec<Value> {
    let mut found = Vec::new();
    fn walk(value: &Value, found: &mut Vec<Value>) {
        match value {
            Value::Object(map) => {
                if map.get("kind").is_some_and(|kind| kind == "button") && map.get("icon").is_some_and(|icon| icon == "chain") {
                    found.push(value.clone());
                }
                map.values().for_each(|inner| walk(inner, found));
            }
            Value::Array(items) => items.iter().for_each(|item| walk(item, found)),
            _ => {}
        }
    }
    walk(tree, &mut found);
    found
}

#[test]
fn the_defaults_read_a_card_at_once_and_leave_the_full_profile_to_yapfast() {
    let manifest: Value = serde_json::from_str(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../plugins/show-connections/yapfast-plugin.json")).unwrap()).unwrap();
    let default = |key: &str| manifest["settings"].as_array().unwrap().iter().find(|setting| setting["key"] == key).unwrap()["default"].clone();
    assert!(manifest["settings"].as_array().unwrap().iter().all(|setting| setting["key"] != "show_modal"), "no full-profile setting: Yapfast lists connections there");
    assert_eq!(default("load"), json!("always"));
    assert_eq!(default("show_popout"), json!(true));
    assert_eq!(default("show_sidebar"), json!(true));

    let mut fake = fake(&[("show_github_orgs", json!(false))]);
    fake.profile_open(ADA, Some("1"));
    // A card reads with the profile it already has: no button, one read.
    assert_eq!(fake.last("people.profile"), json!({ "person": ADA, "server": "1" }));
    let shown = drawn(&fake);
    assert!(!words(&shown).contains("Show connections"));
    let logos = images(&shown);
    // The harness's theme answer isn't a theme: dark logos. Steam, GitHub and X are pictures.
    assert_eq!(logos.len(), 5);
    assert_eq!(logos[0]["src"], "asset:assets/services/steam-dark.png");
    assert_eq!(logos[1]["src"], "asset:assets/services/github-dark.png");
    assert_eq!(logos[2]["src"], "asset:assets/services/twitter-dark.png");
    // A website and a service with no logo of its own are Yapfast's chain glyph, still pressed.
    let chains = glyphs(&shown);
    assert_eq!(chains.len(), 2);
    assert_eq!(chains[0]["tooltip"], "Website: ada.example (verified) \u{b7} Click to open");
    assert_eq!(chains[1]["id"], "c.4");
    assert!(!shown.to_string().contains("link.png"));
    // Size from the setting, verified ones ringed, hover names service and account.
    assert_eq!(logos[0]["width"], 32);
    assert_eq!(logos[0]["selected"], true);
    assert!(logos[1].get("selected").is_none());
    assert_eq!(logos[0]["tooltip"], "Steam: ada_s (verified) \u{b7} Click to copy");
    // Every logo is in one row, so the host wraps them to the card's own width (no rows of a guessed width).
    let logo_rows = shown["rows"].as_array().map(|rows| rows.iter().filter(|row| row.to_string().contains("asset:assets/services")).count());
    assert_eq!(logo_rows, Some(1), "{shown}");
    assert_eq!(logos[1]["tooltip"], "GitHub: ada-l \u{b7} Click to open");
    assert!(words(&shown).contains("Connections"));
    fake.click("profile.section", "c.4", ADA);
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "ada@social.example" }));

    // The full profile already has Yapfast's own Connections: nothing here, no request, even asked to.
    fake.clear();
    fake.profile_open_full("discord:9", None);
    assert!(fake.person_slot("profile.section", "discord:9").is_none());
    assert!(fake.called_with("people.profile").is_empty());
    fake.profile_open_full(ADA, Some("1"));
    assert!(fake.person_slot("profile.section", ADA).is_none(), "a card's section is taken away when the full profile opens");
    assert!(fake.called_with("people.profile").is_empty());
    fake.assert_clean();
}

#[test]
fn the_read_setting_waits_for_a_press() {
    let mut fake = fake(&[("show_github_orgs", json!(false)), ("load", json!("button"))]);
    fake.profile_open(ADA, Some("1"));
    // Only on the button: a card has a button and no request.
    assert!(fake.called_with("people.profile").is_empty());
    assert!(words(&drawn(&fake)).contains("Show connections"));
    fake.click("profile.section", "show", ADA);
    assert_eq!(fake.last("people.profile"), json!({ "person": ADA, "server": "1" }));
    assert_eq!(images(&drawn(&fake)).len(), 5);
    // Beside a DM waits for the button too; the full profile has nothing of ours.
    fake.clear();
    fake.event("profile_open", None, None, false, json!({ "person": "discord:9", "server": null, "large": false, "beside_dm": true }));
    assert!(fake.called_with("people.profile").is_empty());
    assert!(words(&drawn_for(&fake, "discord:9")).contains("Show connections"));
    fake.profile_open_full("discord:11", None);
    assert!(fake.person_slot("profile.section", "discord:11").is_none());
    assert!(fake.called_with("people.profile").is_empty());
    fake.assert_clean();
}

#[test]
fn the_theme_picks_light_or_dark_logos_and_is_read_at_start_and_on_each_profile() {
    let mode = Rc::new(RefCell::new("light".to_owned()));
    let mut fake = themed(&[("show_github_orgs", json!(false))], &mode);
    assert_eq!(fake.called_with("app.theme_mode").len(), 1, "read at start");
    fake.profile_open(ADA, None);
    assert_eq!(fake.called_with("app.theme_mode").len(), 2, "and on a profile opened");
    let logos = images(&drawn(&fake));
    assert_eq!(logos[0]["src"], "asset:assets/services/steam-light.png");
    assert_eq!(logos[2]["src"], "asset:assets/services/twitter-light.png");
    // The theme turns dark: the next profile opened draws the dark logos.
    *mode.borrow_mut() = "dark".to_owned();
    fake.profile_open("discord:12", None);
    assert_eq!(images(&drawn_for(&fake, "discord:12"))[0]["src"], "asset:assets/services/steam-dark.png");
    assert_eq!(fake.called_with("app.theme_mode").len(), 3);
    // The list layout draws the same variant.
    fake.change(json!({ "layout": "list" }));
    assert!(drawn_for(&fake, "discord:12").to_string().contains("steam-dark.png"));
    fake.assert_clean();
}

#[test]
fn every_logo_asset_exists_in_both_variants_and_the_manifest_names_them() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../plugins/show-connections");
    let manifest: Value = serde_json::from_str(&std::fs::read_to_string(format!("{dir}/yapfast-plugin.json")).unwrap()).unwrap();
    let assets = manifest["assets"].as_object().unwrap();
    assert_eq!(assets.len(), 44);
    assert!(!assets.contains_key("link"));
    for (name, path) in assets {
        let path = path.as_str().unwrap();
        assert!(path.ends_with(&format!("{name}.png")) && (name.ends_with("-dark") || name.ends_with("-light")), "{name}: {path}");
        let bytes = std::fs::read(format!("{dir}/{path}")).unwrap_or_else(|why| panic!("{path}: {why}"));
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n", "{path}");
        // Colour type 6: RGBA, so the ground is transparent.
        assert_eq!(bytes[25], 6, "{path} has an alpha channel");
    }
    assert!(!std::path::Path::new(&format!("{dir}/assets/services/link.png")).exists());
}

#[test]
fn every_setting_changes_the_drawing() {
    let mut fake = fake(&[("load", json!("always")), ("show_github_orgs", json!(false))]);
    fake.profile_open(ADA, None);
    assert_eq!(images(&drawn(&fake)).len(), 5);

    // Size and spacing.
    fake.change(json!({ "icon_size": 48, "icon_spacing": "compact" }));
    let tree = drawn(&fake);
    assert_eq!(images(&tree)[0]["width"], 48);
    assert!(!tree.to_string().contains("spacer"), "compact has no spacer");
    fake.change(json!({ "icon_size": 32, "icon_spacing": "roomy" }));
    let spaced = drawn(&fake).to_string();
    assert!(spaced.matches("spacer").count() >= 8, "{spaced}");
    fake.change(json!({ "icon_size": 32, "icon_spacing": "cozy" }));

    // Verified mark and service name on hover.
    fake.change(json!({ "show_verified": false, "tooltip_service": false }));
    let logos = images(&drawn(&fake));
    assert!(logos[0].get("selected").is_none());
    assert_eq!(logos[1]["tooltip"], "ada-l \u{b7} Click to open");
    fake.change(json!({ "show_verified": true, "tooltip_service": true }));

    // Order.
    fake.change(json!({ "order": "service" }));
    let logos = images(&drawn(&fake));
    assert_eq!(logos[0]["text"], "ada-l");
    fake.change(json!({ "order": "name" }));
    assert_eq!(images(&drawn(&fake))[0]["text"], "@ada");
    fake.change(json!({ "order": "profile" }));

    // At most N, the rest named on +N.
    fake.change(json!({ "max_shown": 2 }));
    let tree = drawn(&fake);
    assert_eq!(images(&tree).len(), 2);
    assert!(words(&tree).contains("+3 more"));
    assert!(tree.to_string().contains("Website: ada.example"));
    fake.change(json!({ "max_shown": 0 }));

    // The list layout: a row each, the service under the name, copy buttons.
    fake.change(json!({ "layout": "list" }));
    let tree = drawn(&fake);
    let said = tree.to_string();
    assert!(said.contains("ada_s") && said.contains("Steam") && said.contains("X (Twitter)"), "{said}");
    assert!(tree.to_string().contains("\"id\":\"link.1\"") && !tree.to_string().contains("\"id\":\"link.4\""));
    assert!(tree.to_string().contains("\"icon\":\"check\""));
    fake.change(json!({ "layout": "icons" }));
    fake.assert_clean();
}

#[test]
fn the_service_choice_and_the_surfaces() {
    let mut fake = fake(&[("load", json!("always")), ("show_github_orgs", json!(false)), ("service_mode", json!("only")),
        ("services", json!([{ "service": "steam" }, { "service": "other" }]))]);
    fake.profile_open(ADA, None);
    let kinds: Vec<_> = images(&drawn(&fake)).iter().map(|logo| logo["text"].as_str().unwrap().to_owned()).collect();
    assert_eq!(kinds, ["ada_s"]);
    fake.change(json!({ "service_mode": "hide" }));
    let kinds: Vec<_> = images(&drawn(&fake)).iter().map(|logo| logo["text"].as_str().unwrap().to_owned()).collect();
    assert_eq!(kinds, ["ada-l", "@ada", "ada.example", "ada@social.example"]);
    fake.change(json!({ "service_mode": "all" }));
    assert_eq!(images(&drawn(&fake)).len(), 5);

    // Surfaces: a card off, the DM sidebar on; the section off clears it.
    fake.change(json!({ "show_popout": false }));
    fake.profile_open("discord:2", None);
    assert!(fake.person_slot("profile.section", "discord:2").is_none());
    fake.event("profile_open", None, None, false, json!({ "person": "discord:3", "server": null, "large": false, "beside_dm": true }));
    assert!(fake.person_slot("profile.section", "discord:3").is_some(), "the DM sidebar is on");
    fake.change(json!({ "show_sidebar": false }));
    fake.profile_open_full("discord:4", None);
    assert!(fake.person_slot("profile.section", "discord:4").is_none());
    fake.change(json!({ "show_popout": true, "section": false }));
    fake.profile_open_full("discord:5", None);
    assert!(fake.person_slot("profile.section", "discord:5").is_none());
    fake.assert_clean();
}

#[test]
fn pressing_a_logo_opens_or_copies() {
    let mut fake = fake(&[("load", json!("always")), ("show_github_orgs", json!(false))]);
    fake.profile_open(ADA, None);
    fake.click("profile.section", "c.1", ADA);
    assert_eq!(fake.last("open.url"), json!({ "url": "https://github.com/ada-l" }));
    // No address: its name is copied.
    fake.click("profile.section", "c.0", ADA);
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "ada_s" }));
    assert!(fake.toasts.iter().any(|toast| toast.contains("Copied")));
    // The click setting copies even an account with an address.
    fake.change(json!({ "click": "copy" }));
    fake.click("profile.section", "c.2", ADA);
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "@ada" }));
    // The list layout's buttons copy the name or the link.
    fake.change(json!({ "layout": "list" }));
    fake.click("profile.section", "link.1", ADA);
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "https://github.com/ada-l" }));
    fake.click("profile.section", "copy.3", ADA);
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "ada.example" }));
    fake.assert_clean();
}

#[test]
fn github_organisations_are_one_quiet_lookup_kept() {
    let mut fake = fake(&[("load", json!("always"))]);
    fake.profile_open(ADA, None);
    let logos = images(&drawn(&fake));
    // Five accounts, two organisations (the GitHub logo, each named on hover).
    assert_eq!(logos.len(), 7);
    assert_eq!(logos[5]["tooltip"], "GitHub organisation: analytical");
    assert_eq!(fake.called_with("http.fetch").len(), 1);
    fake.click("profile.section", "c.6", ADA);
    assert_eq!(fake.last("open.url"), json!({ "url": "https://github.com/difference" }));
    // Kept: a second look asks GitHub nothing.
    fake.clear();
    fake.profile_open("discord:7", None);
    fake.profile_open(ADA, None);
    assert!(fake.called_with("http.fetch").is_empty() && fake.called_with("people.profile").len() == 1, "only the new person was read");
    assert_eq!(images(&drawn(&fake)).len(), 7);
    // Switched off, no organisations.
    fake.change(json!({ "show_github_orgs": false }));
    assert_eq!(images(&drawn(&fake)).len(), 5);
    fake.assert_clean();
}

#[test]
fn an_xbox_account_without_an_address_opens_its_page() {
    let mut fake = Fake::new("show-connections")
        .answer("people.profile", |_| {
            ok(json!({ "id": "1", "name": "Bob", "username": "bob", "created_ms": 0, "connections": [
                { "kind": "xbox", "name": "Bob Gamer", "verified": false },
                { "kind": "steam", "name": "bob", "verified": false } ] }))
        })
        .start();
    fake.profile_open(ADA, None);
    let tree = drawn(&fake);
    assert_eq!(images(&tree)[0]["tooltip"], "Xbox: Bob Gamer \u{b7} Click to open");
    fake.click("profile.section", "c.0", ADA);
    assert_eq!(fake.last("open.url"), json!({ "url": "https://www.xbox.com/en-US/play/user/Bob%20Gamer" }));
    // Steam has none: its name is copied.
    fake.click("profile.section", "c.1", ADA);
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "bob" }));
    fake.assert_clean();
}

#[test]
fn organisations_are_kept_in_one_storage_key() {
    let mut fake = fake(&[("load", json!("always"))]);
    fake.profile_open(ADA, None);
    assert!(fake.storage.contains_key("orgs"), "one map key: {:?}", fake.storage.keys().collect::<Vec<_>>());
    assert!(!fake.storage.keys().any(|key| key.starts_with("orgs:")));
    assert_eq!(fake.storage["orgs"]["ada-l"]["orgs"], json!(["analytical", "difference"]));
    fake.assert_clean();
}

#[test]
fn failures_and_empty_profiles_are_quiet() {
    // A GitHub failure leaves the accounts as they are.
    let mut failing = Fake::new("show-connections")
        .answer("people.profile", |_| profile())
        .answer("http.fetch", |_| github_orgs(403, &json!({ "message": "rate limit" })))
        .setting("load", json!("always"))
        .start();
    failing.profile_open(ADA, None);
    assert_eq!(images(&drawn(&failing)).len(), 5);
    failing.assert_clean();

    // No accounts: nothing drawn on its own, a line when asked by the button.
    let mut none = Fake::new("show-connections")
        .answer("people.profile", |_| ok(json!({ "id": "1", "name": "Bob", "username": "bob", "created_ms": 0, "connections": [] })))
        .setting("load", json!("button"))
        .start();
    none.profile_open(ADA, None);
    none.click("profile.section", "show", ADA);
    assert!(words(&drawn(&none)).contains("No linked accounts."));
    none.change(json!({ "load": "always" }));
    none.profile_open("discord:8", None);
    assert!(none.person_slot("profile.section", "discord:8").is_none());
    none.assert_clean();

    // A profile that can't be read: quiet by itself, says why on the button.
    let mut broken = Fake::new("show-connections").answer("people.profile", |_| json!({ "unsupported": true })).start();
    broken.profile_open(ADA, None);
    assert!(broken.person_slot("profile.section", ADA).is_none());
    assert!(broken.toasts.is_empty() && broken.notices.is_empty());
    broken.assert_clean();
}

#[test]
fn drawings_are_kept_for_the_review() {
    let mut fake = fake(&[("load", json!("always"))]);
    fake.profile_open(ADA, None);
    fake.keep_drawings("show-connections");
}
