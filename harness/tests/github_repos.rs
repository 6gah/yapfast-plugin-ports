//! GitHub Repos in the helper: the profile's GitHub connection leads to its
//! repositories, its organisations' as tabs, kept for the next look.
use ports_harness::{Fake, base64, ok, words};
use serde_json::{Value, json};

const ADA: &str = "discord:175928847299117063";

fn github(status: u16, body: &Value, left: &str) -> Value {
    let text = body.to_string();
    ok(json!({
        "status": status,
        "headers": [["content-type", "application/json"], ["x-ratelimit-remaining", left], ["x-ratelimit-limit", "60"], ["x-ratelimit-reset", "1767229200"]],
        "url": "https://api.github.com/",
        "bytes": text.len(),
        "body_base64": base64(text.as_bytes()),
    }))
}

fn start() -> Fake {
    Fake::new("github-repos")
        .answer("people.get", |_| ok(json!({ "id": ADA, "name": "Ada" })))
        .answer("app.locale", |_| ok(json!({ "locale": "en-GB", "utc_offset_minutes": 0 })))
        .answer("people.profile", |_| {
            ok(json!({ "id": "175928847299117063", "name": "Ada", "username": "ada", "created_ms": 0,
                "connections": [{ "kind": "steam", "name": "x", "verified": true }, { "kind": "github", "name": "ada-l", "verified": true, "url": "https://github.com/ada-l" }] }))
        })
        .start()
}

#[test]
fn a_profile_shows_its_github_repositories() {
    let mut fake = start();
    assert!(fake.slots.get("profile.section").is_none(), "nothing for everyone");
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("settings_form") && page.contains("org_sort"), "{page}");

    // A card has the original's GitHub Repositories card; the full profile loads them at once.
    fake.profile_open(ADA, Some("1"));
    assert!(words(fake.person_slot("profile.section", ADA).unwrap()).contains("GitHub Repositories"));
    assert!(fake.called_with("http.fetch").is_empty() && fake.called_with("people.profile").is_empty());
    fake.profile_open_full(ADA, Some("1"));
    assert_eq!(fake.last("people.profile")["person"], ADA);
    assert_eq!(fake.last("people.profile")["person"], ADA);
    let asked: Vec<String> = fake.waiting("http.fetch").iter().map(|request| request["url"].as_str().unwrap().to_owned()).collect();
    assert_eq!(
        asked,
        [
            "https://api.github.com/users/ada-l",
            "https://api.github.com/users/ada-l/repos?per_page=100&type=owner&sort=pushed",
            "https://api.github.com/users/ada-l/orgs"
        ]
    );
    assert!(words(fake.person_slot("profile.section", ADA).unwrap()).contains("Loading repositories"));
    fake.finish("http.fetch", github(200, &json!({ "login": "ada-l", "public_repos": 3, "avatar_url": "https://avatars.githubusercontent.com/u/1?v=4" }), "57"));
    fake.finish(
        "http.fetch",
        github(
            200,
            &json!([
                { "name": "engine", "html_url": "https://github.com/ada-l/engine", "description": "Difference engine", "stargazers_count": 12, "language": "Rust", "fork": false },
                { "name": "notes", "html_url": "https://github.com/ada-l/notes", "stargazers_count": 40, "language": null, "fork": true }
            ]),
            "56",
        ),
    );
    fake.finish("http.fetch", github(200, &json!([{ "login": "analytical" }]), "55"));
    let org = fake.waiting("http.fetch");
    assert_eq!(org[0]["url"], "https://api.github.com/orgs/analytical/repos?per_page=100&type=public");
    fake.finish("http.fetch", github(200, &json!([{ "name": "mill", "html_url": "https://github.com/analytical/mill", "stargazers_count": 1, "language": "C" }]), "54"));

    let section = fake.person_slot("profile.section", ADA).unwrap().clone();
    let shown = words(&section);
    // Most stars first, the fork marked, the organisation a tab of its own.
    assert!(shown.find("notes").unwrap() < shown.find("engine").unwrap(), "{shown}");
    assert!(shown.contains("⭐ 40") && shown.contains("fork") && section.to_string().contains("Difference engine"));
    assert!(section.to_string().contains("\"label\":\"analytical 1\""), "{section}");
    // A repository is pressed to open it.
    fake.click("profile.section", "repo.0", ADA);
    assert_eq!(fake.last("open.url"), json!({ "url": "https://github.com/ada-l/notes" }));
    // 54 of 60 left is no news on someone's profile: the words are Refresh's tooltip.
    assert!(!shown.contains("unsigned lookups"), "{shown}");
    assert!(section.to_string().contains("54 of GitHub's 60 unsigned lookups"), "{section}");
    fake.keep_drawings("github-repos");

    // Kept: the dialog from her menu asks GitHub nothing.
    assert!(fake.storage.contains_key("gh:ada-l"));
    fake.clear();
    fake.menu("repos", ADA);
    assert!(fake.called_with("http.fetch").is_empty());
    assert!(words(&fake.slots["dialog"]).contains("engine"));

    // Refresh asks again; a used-up limit says when it starts again.
    fake.click("dialog", "refresh", ADA);
    for _ in 0..3 {
        fake.finish("http.fetch", github(403, &json!({ "message": "API rate limit exceeded" }), "0"));
    }
    assert!(words(&fake.slots["dialog"]).contains("limit of 60 unsigned lookups an hour is used up"));
    fake.assert_clean();
}

#[test]
fn no_github_linked() {
    let mut fake = Fake::new("github-repos")
        .answer("people.get", |_| ok(json!({ "id": ADA, "name": "Ada" })))
        .answer("people.profile", |_| ok(json!({ "id": "1", "name": "Ada", "username": "ada", "created_ms": 0, "connections": [] })))
        .setting("orgs", json!(false))
        .start();
    fake.menu("repos", ADA);
    assert!(words(&fake.slots["dialog"]).contains("hasn't linked a GitHub account"));
    assert!(fake.called_with("http.fetch").is_empty());
    fake.assert_clean();
}

#[test]
fn a_profile_without_github_gets_nothing_and_the_modes_differ() {
    let mut fake = Fake::new("github-repos")
        .answer("people.get", |_| ok(json!({ "id": ADA, "name": "Ada" })))
        .answer("people.profile", |_| ok(json!({ "id": "1", "name": "Ada", "username": "ada", "created_ms": 0, "connections": [] })))
        .setting("when", json!("always"))
        .start();
    fake.profile_open("5", Some("1"));
    assert!(fake.person_slot("profile.section", "5").is_none());
    assert!(fake.called_with("http.fetch").is_empty());
    // Pressed by hand, the same says why.
    fake.change(json!({ "when": "button" }));
    assert!(words(&fake.slots["profile.section"]).contains("GitHub Repositories"));
    // Pressed, the card opens the dialog, which says why.
    fake.click("profile.section", "show", "5");
    assert!(words(&fake.slots["dialog"]).contains("hasn't linked a GitHub account"));
    fake.assert_clean();
}
