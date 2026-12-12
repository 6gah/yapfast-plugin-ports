//! GitHub Repos, function pass: bare person ids from `profile_open` and the user menu reach
//! `people.get`/`people.profile`, and only validated GitHub addresses are fetched or opened.
use ports_harness::{Fake, base64, ok, real, words};
use serde_json::{Value, json};

fn github(status: u16, body: &Value) -> Value {
    let text = body.to_string();
    ok(json!({ "status": status, "headers": [["content-type", "application/json"]], "url": "https://api.github.com/",
        "bytes": text.len(), "body_base64": base64(text.as_bytes()) }))
}

fn start(login: Option<&'static str>) -> Fake {
    Fake::new("github-repos")
        .answer("people.get", |payload| {
            assert_eq!(payload["person"], real::ALICE, "people.get finds bare ids only");
            ok(json!({ "id": real::ALICE, "name": "alice", "display_name": "Alice" }))
        })
        .answer("app.locale", |_| ok(json!({ "locale": "en-GB", "utc_offset_minutes": 0 })))
        .answer("people.profile", move |_| {
            let connections = match login {
                Some(login) => json!([{ "kind": "GitHub", "name": login, "verified": true }]),
                None => json!([{ "kind": "steam", "name": "x", "verified": true }]),
            };
            ok(json!({ "id": real::ALICE, "name": "alice", "username": "alice", "created_ms": 0, "connections": connections }))
        })
        .start()
}

#[test]
fn the_full_profile_fetches_the_linked_login_only() {
    let mut fake = start(Some("ada-l"));
    fake.profile_open_full(real::ALICE, Some(real::GUILD));
    assert_eq!(fake.last("people.profile")["person"], real::ALICE);
    let asked: Vec<String> = fake.waiting("http.fetch").iter().map(|r| r["url"].as_str().unwrap().to_owned()).collect();
    assert_eq!(asked[0], "https://api.github.com/users/ada-l");
    assert!(asked.iter().all(|url| url.starts_with("https://api.github.com/") && !url.contains("discord") && !url.contains(real::ALICE)), "{asked:?}");
    fake.finish("http.fetch", github(200, &json!({ "login": "ada-l", "public_repos": 1 })));
    fake.finish("http.fetch", github(200, &json!([{ "name": "engine", "html_url": "https://github.com/ada-l/engine", "stargazers_count": 3, "language": "Rust" }])));
    fake.finish("http.fetch", github(200, &json!([])));
    let shown = words(fake.person_slot("profile.section", real::ALICE).expect("drawn for the bare profile id"));
    assert!(shown.contains("engine") && !shown.contains("discord:"), "{shown}");
    fake.click("profile.section", "repo.0", real::ALICE);
    assert_eq!(fake.last("open.url"), json!({ "url": "https://github.com/ada-l/engine" }));
}

#[test]
fn the_user_menu_opens_a_dialog_for_the_bare_target() {
    let mut fake = start(Some("ada-l"));
    fake.menu("repos", &real::menu_person(real::ALICE));
    assert_eq!(fake.last("people.profile")["person"], real::ALICE);
    assert!(fake.slots.contains_key("dialog"));
    fake.finish("http.fetch", github(200, &json!({ "login": "ada-l", "public_repos": 0 })));
    fake.finish("http.fetch", github(200, &json!([])));
    fake.finish("http.fetch", github(200, &json!([])));
    let dialog = words(&fake.slots["dialog"]);
    assert!(dialog.contains("ada-l's GitHub Repositories") && !dialog.contains(real::ALICE), "{dialog}");
    fake.click("dialog", "github", real::ALICE);
    assert_eq!(fake.last("open.url"), json!({ "url": "https://github.com/ada-l?tab=repositories" }));
}

#[test]
fn no_connection_says_so_by_name_and_a_bad_login_is_never_fetched() {
    let mut fake = start(None);
    fake.menu("repos", &real::menu_person(real::ALICE));
    let dialog = words(&fake.slots["dialog"]);
    assert!(dialog.contains("Alice hasn't linked a GitHub account"), "{dialog}");
    assert!(fake.called_with("http.fetch").is_empty());
    let mut bad = start(Some("../../evil?x=1"));
    bad.menu("repos", &real::menu_person(real::ALICE));
    assert!(bad.called_with("http.fetch").is_empty() && bad.waiting("http.fetch").is_empty());
}

#[test]
fn section_and_when_settings() {
    let mut fake = start(Some("ada-l"));
    fake.change(json!({ "section": false }));
    fake.profile_open_full(real::ALICE, Some(real::GUILD));
    assert!(fake.called_with("people.profile").is_empty(), "section off: nothing asked");
    fake.change(json!({ "section": true, "when": "always" }));
    fake.profile_open(real::ALICE, Some(real::GUILD));
    assert_eq!(fake.last("people.profile")["person"], real::ALICE, "always looks up on a card too");
}
