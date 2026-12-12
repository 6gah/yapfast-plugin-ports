//! Show Me Your Name in the helper: the name Yapfast shows is made from the
//! names the plugin knows, the settings change it, and nothing else is asked.
use ports_harness::{Fake, ok, pending, words};
use serde_json::{Value, json};

const ADA: &str = "111111111111111111";
const BO: &str = "222222222222222222";
const SERVER: &str = "999999999999999999";

/// Gives `person` the custom nickname `nickname` through their menu.
fn nickname(fake: &mut Fake, person: &str, nickname: &str) {
    fake.menu("nickname", person);
    fake.set_widget("dialog", "name", nickname, "");
    fake.click("dialog", "save", "");
}

fn name(answer: &Value) -> &str {
    answer["display_name"].as_str().unwrap_or_default()
}

#[test]
fn starts_with_no_settings_and_changes_nothing_alone() {
    let mut fake = Fake::new("show-me-your-name").start();
    let page = words(&fake.slots["settings.page"]);
    for part in ["Format", "Preview", "Where it shows", "Whose names", "Streamer mode", "Custom nicknames"] {
        assert!(page.contains(part), "{part}: {page}");
    }
    // The sample: nickname, [display name], (@username), in the default format.
    assert!(page.contains("Ada [Ada Lovelace] (@ada_l)"), "{page}");
    // Yapfast's own name, the username and the display name are one name: no change.
    assert!(fake.identity(ADA, Some(SERVER), "Ada").is_null());
    assert!(fake.identity(ADA, None, "Ada").is_null());
    assert!(fake.calls.iter().all(|call| !call.method.starts_with("people.")), "nothing asked: {:?}", fake.methods());
    fake.assert_clean();
}

#[test]
fn a_custom_nickname_is_shown_with_the_username_after_it() {
    let mut fake = Fake::new("show-me-your-name")
        .answer("people.get", |_| ok(json!({ "id": ADA, "name": "Ada", "display_name": "ada", "avatar": "https://cdn.discordapp.com/avatars/a.png" })))
        .start();
    fake.menu("nickname", ADA);
    let dialog = words(&fake.slots["dialog"]);
    assert!(dialog.contains("SMYN Nickname") && dialog.contains("{custom}") && dialog.contains("Reset SMYN nickname"), "{dialog}");
    fake.set_widget("dialog", "name", "  Boss ", "");
    fake.keep_drawings("show-me-your-name-dialog");
    fake.click("dialog", "save", "");
    assert_eq!(fake.storage["names"][ADA], "Boss");
    assert!(!fake.slots.contains_key("dialog"), "the window closes");
    assert!(fake.toasts.iter().any(|toast| toast.contains("Saved your nickname for Ada")), "{:?}", fake.toasts);
    assert!(!fake.called_with("identity.refresh").is_empty(), "everyone is asked again");
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("Custom nicknames \u{b7} 1") && page.contains("Boss") && page.contains("\"Edit\"") && page.contains("\"Remove\""), "{page}");
    fake.keep_drawings("show-me-your-name-page");
    let answer = fake.identity(ADA, Some(SERVER), "Ada");
    assert_eq!(name(&answer), "Boss (@Ada)");
    assert_eq!(answer["places"], json!(["message", "mention", "member_list", "voice", "typing", "profile"]));
    assert!(fake.identity(BO, Some(SERVER), "Bo").is_null(), "others stay as they are");
    // Reset takes it back.
    fake.menu("nickname", ADA);
    fake.click("dialog", "reset", "");
    assert!(fake.storage["names"].as_object().unwrap().is_empty());
    assert!(fake.identity(ADA, Some(SERVER), "Ada").is_null());
    assert!(words(&fake.slots["settings.page"]).contains("Nobody yet"));
    fake.assert_clean();
}

#[test]
fn the_format_the_separator_and_the_template_change_the_name() {
    let mut fake = Fake::new("show-me-your-name").stored("names", json!({ ADA: "Boss" })).start();
    let show = |fake: &mut Fake| name(&fake.identity(ADA, Some(SERVER), "Ada")).to_owned();
    assert_eq!(show(&mut fake), "Boss (@Ada)");
    for (format, wanted) in [("user_nick", "Ada (Boss)"), ("nick_user", "Boss (Ada)"), ("nick_at_user", "Boss (@Ada)"), ("nick", "Boss")] {
        fake.change(json!({ "format": format }));
        assert_eq!(show(&mut fake), wanted, "{format}");
    }
    // The username alone is Yapfast's own name here: nothing to change.
    fake.change(json!({ "format": "user" }));
    assert!(fake.identity(ADA, Some(SERVER), "Ada").is_null());
    // Equicord's template, as typed.
    fake.change(json!({ "format": "custom", "template": "{custom} |{user}" }));
    assert_eq!(show(&mut fake), "Boss |Ada");
    // One that isn't valid falls back on the default, and the page says so.
    fake.change(json!({ "template": "{boss} nobody" }));
    assert_eq!(show(&mut fake), "Boss (@Ada)");
    assert!(words(&fake.slots["settings.page"]).contains("isn't a name"), "{}", words(&fake.slots["settings.page"]));
    fake.change(json!({ "format": "everything" }));
    // Separators.
    for (separator, wanted) in [("none", "Boss(@Ada)"), ("dot", "Boss \u{b7} (@Ada)"), ("bar", "Boss | (@Ada)"), ("comma", "Boss, (@Ada)")] {
        fake.change(json!({ "separator": separator }));
        assert_eq!(show(&mut fake), wanted, "{separator}");
    }
    fake.change(json!({ "separator": "custom", "separator_text": " ~ " }));
    assert_eq!(show(&mut fake), "Boss ~ (@Ada)");
    fake.change(json!({ "separator": "space" }));
    // Repeated names: kept when asked, left out otherwise.
    fake.change(json!({ "remove_duplicates": false }));
    assert_eq!(show(&mut fake), "Boss [Ada] (@Ada)");
    fake.change(json!({ "remove_duplicates": true }));
    assert_eq!(show(&mut fake), "Boss (@Ada)");
    assert!(!fake.called_with("identity.refresh").is_empty(), "a changed setting asks again");
    fake.assert_clean();
}

#[test]
fn it_shows_only_where_it_is_switched_on() {
    let mut fake = Fake::new("show-me-your-name").stored("names", json!({ ADA: "Boss" })).start();
    fake.change(json!({ "messages": false, "voice": false }));
    assert_eq!(fake.identity(ADA, Some(SERVER), "Ada")["places"], json!(["mention", "member_list", "typing", "profile"]));
    fake.change(json!({ "mentions": false, "member_list": false, "typing": false, "profiles": false }));
    assert!(fake.identity(ADA, Some(SERVER), "Ada").is_null(), "no place, no answer");
    fake.change(json!({ "messages": true }));
    assert_eq!(fake.identity(ADA, None, "Ada")["places"], json!(["message"]));
    fake.assert_clean();
}

#[test]
fn people_can_be_left_out_and_nicknames_kept_to_dms() {
    let mut fake = Fake::new("show-me-your-name").stored("names", json!({ ADA: "Boss", BO: "Bobby" })).start();
    fake.change(json!({ "skip_people": [ADA] }));
    assert!(fake.identity(ADA, Some(SERVER), "Ada").is_null());
    assert_eq!(name(&fake.identity(BO, Some(SERVER), "Bo")), "Bobby (@Bo)");
    fake.change(json!({ "skip_people": [], "custom_only_dms": true }));
    // In a server the nickname isn't used; in a DM it is.
    assert!(fake.identity(ADA, Some(SERVER), "Ada").is_null());
    assert_eq!(name(&fake.identity(ADA, None, "Ada")), "Boss (@Ada)");
    fake.assert_clean();
}

#[test]
fn streamer_mode_cuts_the_names() {
    let mut fake = Fake::new("show-me-your-name").stored("names", json!({ ADA: "Boss" })).start();
    fake.change(json!({ "streamer": "usernames" }));
    assert_eq!(name(&fake.identity(ADA, Some(SERVER), "Ada")), "Boss (@A...)");
    fake.change(json!({ "streamer": "all" }));
    assert_eq!(name(&fake.identity(ADA, Some(SERVER), "Ada")), "B... (@A...)");
    fake.change(json!({ "streamer": "off" }));
    assert_eq!(name(&fake.identity(ADA, Some(SERVER), "Ada")), "Boss (@Ada)");
    fake.assert_clean();
}

#[test]
fn a_name_longer_than_yapfast_takes_is_cut() {
    let long = "x".repeat(40);
    let mut fake = Fake::new("show-me-your-name").stored("names", json!({ ADA: long })).start();
    fake.change(json!({ "format": "custom", "template": "{custom} [{custom}] ({user})" }));
    let shown = fake.identity(ADA, Some(SERVER), "Ada");
    assert!(shown["display_name"].as_str().unwrap().chars().count() <= 64, "{shown}");
    fake.assert_clean();
}

#[test]
fn tell_nicknames_from_display_names_asks_once_per_person_and_server() {
    let mut fake = Fake::new("show-me-your-name")
        .answer("people.profile", |payload| pending(&payload.to_string()))
        .start();
    // Off by default: the profile isn't fetched.
    let _ = fake.identity(ADA, Some(SERVER), "Addie");
    assert!(fake.called_with("people.profile").is_empty());
    fake.change(json!({ "split_names": true }));
    let first = fake.identity(ADA, Some(SERVER), "Addie");
    assert_eq!(name(&first), "", "until the profile answers");
    let _ = fake.identity(ADA, Some(SERVER), "Addie");
    assert_eq!(fake.called_with("people.profile").len(), 1, "once");
    assert_eq!(fake.last("people.profile"), json!({ "person": ADA, "server": SERVER }));
    // A DM has no server nickname: not asked.
    let _ = fake.identity(BO, None, "Bo");
    assert_eq!(fake.called_with("people.profile").len(), 1);
    fake.clear();
    fake.finish(
        "people.profile",
        ok(json!({ "id": ADA, "name": "Ada Lovelace", "username": "ada_l", "mutual_servers": [{ "id": "1", "nick": "Other" }, { "id": SERVER, "nick": "Addie" }] })),
    );
    assert!(fake.called_with("identity.refresh").iter().any(|call| call["person"] == ADA), "{:?}", fake.methods());
    // Yapfast's name is the username here (the harness sends it as both).
    let split = fake.identity(ADA, Some(SERVER), "ada_l");
    assert_eq!(name(&split), "Addie [Ada Lovelace] (@ada_l)");
    fake.assert_clean();
}

#[test]
fn a_missing_username_is_found_once_from_the_member_list_then_one_by_one() {
    let mut fake = Fake::new("show-me-your-name")
        .answer("people.members", |_| pending("members"))
        .answer("people.get", |payload| pending(&payload.to_string()))
        .stored("names", json!({}))
        .start();
    // An author with no name and no username yet: nothing to say.
    assert!(fake.identity(ADA, Some(SERVER), "").is_null());
    assert_eq!(fake.called_with("people.members").len(), 1);
    // More questions in a hurry don't ask again.
    assert!(fake.identity(BO, Some(SERVER), "").is_null());
    assert_eq!(fake.called_with("people.members").len(), 1, "once per 25 questions");
    fake.clear();
    fake.finish("people.members", ok(json!([{ "id": ADA, "name": "Ada", "display_name": "ada_l", "roles": [] }])));
    // Ada's username is known; Bo, who isn't listed, is asked about alone.
    assert!(fake.called_with("identity.refresh").iter().any(|call| call["person"].is_null()), "{:?}", fake.methods());
    assert_eq!(fake.called_with("people.get"), [json!({ "person": BO })]);
    assert_eq!(name(&fake.identity(ADA, Some(SERVER), "")), "ada_l");
    // A friend outside the list: people.get's display name is the nickname.
    fake.clear();
    fake.finish("people.get", ok(json!({ "id": BO, "name": "Bo", "display_name": "Bobby", "own": false })));
    assert!(fake.called_with("identity.refresh").iter().any(|call| call["person"] == BO));
    assert_eq!(name(&fake.identity(BO, None, "")), "Bobby");
    fake.change(json!({ "friend_only_dms": true }));
    assert_eq!(name(&fake.identity(BO, None, "")), "Bobby", "in a DM");
    assert!(fake.identity(BO, Some(SERVER), "").is_null(), "not in a server");
    fake.assert_clean();
}

#[test]
fn a_failed_lookup_is_quiet() {
    let mut fake = Fake::new("show-me-your-name")
        .answer("people.members", |_| json!({ "error": { "message": "no member list is open" } }))
        .start();
    assert!(fake.identity(ADA, Some(SERVER), "").is_null());
    assert!(fake.identity(ADA, Some(SERVER), "Ada").is_null());
    assert!(fake.toasts.is_empty() && fake.notices.is_empty());
    fake.assert_clean();
}

#[test]
fn the_page_picks_people_by_name_and_removes_their_nicknames() {
    let mut fake = Fake::new("show-me-your-name")
        .answer("people.friends", |_| ok(json!([{ "id": BO, "name": "Bo", "username": "bo", "avatar": "https://cdn.discordapp.com/avatars/b.png" }])))
        .answer("people.get", |_| ok(json!({ "id": BO, "name": "Bo", "display_name": "bo", "avatar": "https://cdn.discordapp.com/avatars/b.png" })))
        .start();
    fake.input(json!({ "kind": "widget", "slot": "settings.page", "id": "#opened", "value": "", "subject": "" }));
    assert!(words(&fake.slots["settings.page"]).contains("Give someone a nickname"));
    fake.set_widget("settings.page", "named.pick", "Bo", "");
    fake.click("settings.page", "named.add", "");
    assert!(words(&fake.slots["dialog"]).contains("SMYN Nickname"));
    fake.set_widget("dialog", "name", "Bobby", "");
    fake.click("dialog", "save", "");
    assert_eq!(fake.storage["names"][BO], "Bobby");
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("Custom nicknames \u{b7} 1") && page.contains("Bobby"), "{page}");
    assert_eq!(name(&fake.identity(BO, Some(SERVER), "Bo")), "Bobby (@Bo)");
    // Remove takes the nickname with the person.
    fake.click("settings.page", "named.remove.0", "");
    assert!(fake.storage["names"].as_object().unwrap().is_empty());
    assert!(fake.identity(BO, Some(SERVER), "Bo").is_null());
    // An empty save is a reset.
    nickname(&mut fake, BO, "   ");
    assert!(fake.storage["names"].as_object().unwrap().is_empty());
    fake.keep_drawings("show-me-your-name");
    fake.assert_clean();
}
