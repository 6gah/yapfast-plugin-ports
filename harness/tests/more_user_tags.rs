//! More User Tags in the helper: bots, roles, listed and picked people get
//! their tags in the member list, and staff the original's tags.
use ports_harness::Fake;
use serde_json::json;

#[test]
fn tags_follow_the_settings() {
    let mut fake = Fake::new("more-user-tags")
        .setting("roles", json!([{ "role": "555555555555555555", "tag": "MOD", "tone": "warning" }]))
        .setting("people", json!([{ "id": "111111111111111111", "tag": "BFF", "tone": "success" }]))
        .start();
    // Yapfast tags bots APP itself: no tag of ours on a bot with nothing else to say.
    assert_eq!(fake.member("9", "a bot", true, &[]), json!(null));
    assert_eq!(fake.member("8", "mod", false, &["555555555555555555"]), json!({ "text": "MOD", "tone": "warning" }));
    assert_eq!(fake.member("111111111111111111", "ada", false, &[]), json!({ "text": "BFF", "tone": "success" }));
    assert_eq!(fake.member("7", "nobody", false, &["1"]), json!(null));
    // Migrated people and role rows tag nobody from the menu.
    assert!(fake.storage.get("menu_tagged").is_none_or(|set| set.as_array().is_some_and(Vec::is_empty)), "{:?}", fake.storage);
    assert_eq!(fake.member("777777777777777777", "tagged", false, &[]), json!(null));
    fake.menu("tag", "777777777777777777");
    assert_eq!(fake.member("777777777777777777", "tagged", false, &[]), json!({ "text": "TAGGED", "tone": "success" }));
    fake.keep_drawings("more-user-tags");
    fake.assert_clean();
}

#[test]
fn owners_admins_and_moderators_from_permissions() {
    let mut fake = Fake::new("more-user-tags").start();
    // The owner has Yapfast's crown in the member list, so no tag there (not an Admin one either);
    // in chat, where Yapfast has no crown, the Owner tag shows once the list has shown them.
    assert_eq!(fake.member_with("1", "o", false, &[], &[], true, "8"), json!(null));
    assert_eq!(fake.decorate("discord:s1:c1", "d:0", "1", "hi", false)["author"], json!([{ "text": "OWNER", "tone": "accent" }]));
    fake.change(json!({ "owner_messages": false }));
    assert_eq!(fake.decorate("discord:s1:c1", "d:00", "1", "hi", false)["author"], json!([{ "text": "ADMIN", "tone": "accent" }]));
    fake.change(json!({ "owner_messages": true }));
    assert_eq!(fake.member_with("2", "a", false, &[], &[], false, "8"), json!({ "text": "ADMIN", "tone": "accent" }));
    assert_eq!(fake.member_with("3", "m", false, &[], &[], false, &(1u64 << 40).to_string()), json!({ "text": "CHAT MOD", "tone": "accent" }));
    assert_eq!(fake.member_with("5", "k", false, &[], &[], false, "2"), json!({ "text": "MOD", "tone": "accent" }));
    assert_eq!(fake.member_with("6", "s", false, &[], &[], false, &(1u64 << 28).to_string()), json!({ "text": "STAFF", "tone": "accent" }));
    assert_eq!(fake.member_with("7", "v", false, &[], &[], false, &(1u64 << 22).to_string()), json!({ "text": "VC MOD", "tone": "accent" }));
    assert_eq!(fake.member_with("4", "n", false, &[], &[], false, "1024"), json!(null));
}

#[test]
fn old_lists_move_to_pickers_and_tags_show_in_chat() {
    let mut fake = Fake::new("more-user-tags")
        .setting("roles", json!([{ "role": "555555555555555555", "tag": "MOD", "tone": "warning" }]))
        .answer("servers.list", |_| ports_harness::ok(json!([{ "id": "s1", "name": "Cats", "muted": false }])))
        .answer("servers.details", |_| ports_harness::ok(json!({ "roles": [
            { "id": "s1", "name": "@everyone", "position": 0 },
            { "id": "666666666666666666", "name": "Artist", "position": 2, "colour": 3447003 }
        ] })))
        .start();
    assert_eq!(fake.storage["tag_roles"]["roles"][0]["id"], "555555555555555555", "{:?}", fake.storage);
    assert_eq!(fake.storage["tag_roles_looks"]["555555555555555555"], json!({ "tag": "MOD", "tone": "warning" }));

    // The member list shows an admin; their message gets the same tag.
    assert_eq!(fake.member_with("2", "a", false, &[], &[], false, "8"), json!({ "text": "ADMIN", "tone": "accent" }));
    assert_eq!(fake.decorate("discord:s1:c1", "d:1", "2", "hi", false)["author"], json!([{ "text": "ADMIN", "tone": "accent" }]));
    assert_eq!(fake.member("8", "mod", false, &["555555555555555555"]), json!({ "text": "MOD", "tone": "warning" }));
    assert_eq!(fake.decorate("discord:s1:c1", "d:2", "8", "hi", false)["author"][0]["text"], "MOD");
    // Show in messages off for Admin: the list keeps it, chat doesn't.
    fake.change(json!({ "admin_messages": false }));
    assert!(fake.decorate("discord:s1:c1", "d:3", "2", "hi", false).get("author").is_none());
    assert_eq!(fake.member_with("2", "a", false, &[], &[], false, "8")["text"], "ADMIN");
    // A bot with permissions gets their tags, unless asked not to; never a BOT tag.
    assert_eq!(fake.member_with("9", "b", true, &[], &[], false, "8")["text"], "ADMIN");
    fake.change(json!({ "dont_show_for_bots": true }));
    assert!(fake.member_with("9", "b", true, &[], &[], false, "8").is_null());

    // The page: a section per tag with its example, then the role list; a
    // role is picked by name and gets its name as its tag.
    fake.input(json!({ "kind": "widget", "slot": "settings.page", "id": "#opened", "value": "", "subject": "" }));
    let page = fake.slots["settings.page"].to_string();
    for title in ["Owner Tag", "Chat Mod Tag", "Preview", "Role Tags", "Tags for People"] {
        assert!(page.contains(title), "{title}: {page}");
    }
    assert!(!page.contains("owner_members") && !page.contains("\"bot\"") && !page.contains("bot_tone"), "no member-list owner tag, no bot tag: {page}");
    assert!(!page.contains(r#""roles""#) && !page.contains(r#""people""#), "old lists hidden: {page}");
    fake.set_widget("settings.page", "tag_roles.server", "Cats", "");
    assert!(fake.slots["settings.page"].to_string().contains("Tag a role"));
    fake.set_widget("settings.page", "tag_roles.pick", "Artist", "");
    fake.click("settings.page", "tag_roles.add", "");
    assert_eq!(fake.storage["tag_roles"]["roles"][1]["name"], "Artist");
    assert_eq!(fake.storage["tag_roles_looks"]["666666666666666666"]["tag"], "ARTIST");
    fake.set_widget("settings.page", "look.tag_roles.tag.1", "ART", "");
    fake.set_widget("settings.page", "look.tag_roles.tone.1", "Green", "");
    assert_eq!(fake.member("7", "artist", false, &["666666666666666666"]), json!({ "text": "ART", "tone": "success" }));
    fake.keep_drawings("more-user-tags-page");
    fake.assert_clean();
}

#[test]
fn an_old_picked_id_set_is_dropped_and_the_old_label_becomes_tagged() {
    let mut fake = Fake::new("more-user-tags")
        .stored("picked", json!(["1375166683429474405", "904798961783697408"]))
        .start();
    assert_eq!(fake.member("1375166683429474405", "a", false, &[]), json!(null));
    assert_eq!(fake.member("904798961783697408", "b", false, &[]), json!(null));
    fake.menu("tag", "904798961783697408");
    assert_eq!(fake.member("904798961783697408", "b", false, &[]), json!({ "text": "TAGGED", "tone": "success" }));
    assert_eq!(fake.member("1375166683429474405", "a", false, &[]), json!(null));
    fake.menu("tag", "904798961783697408");
    assert_eq!(fake.member("904798961783697408", "b", false, &[]), json!(null));
}
