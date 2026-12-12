//! Friend Invites in the helper: the list on the page and in the dialog, Create, Copy and Revoke all, the three commands,
//! every setting, and quiet failures.
use ports_harness::{Fake, denied, ok, words};
use serde_json::json;

fn two() -> serde_json::Value {
    json!([
        { "code": "abcDEF", "expires_at": "2099-01-01T00:00:00+00:00", "uses": 1, "max_uses": 5 },
        { "code": "zzz-1", "expires_at": null, "uses": 0, "max_uses": 0 }
    ])
}

fn start() -> ports_harness::Builder {
    Fake::new("friend-invites")
        .answer("friends.invites", |_| ok(two()))
        .answer("friends.invite_create", |_| ok(json!({ "code": "newone", "expires_at": "2099-01-02T00:00:00Z", "uses": 0, "max_uses": 1 })))
        .answer("friends.invites_revoke", |_| ok(json!(true)))
        .answer("clipboard.write", |_| ok(json!(true)))
        .answer("app.locale", |_| ok(json!({ "utc_offset_minutes": 0 })))
}

#[test]
fn starts_with_no_settings_and_asks_nothing() {
    let fake = Fake::new("friend-invites").start();
    assert!(fake.called_with("friends.invites").is_empty(), "nothing is asked of Discord until the page is opened");
    let page = words(&fake.slots["settings.page"]);
    assert!(page.contains("Friend codes") && page.contains("Create"), "{page}");
    let add = words(&fake.slots["friends.add"]);
    assert!(add.contains("Friend Codes") && add.contains("Press Refresh") && add.contains("Create"), "{add}");
    fake.assert_clean();
}

#[test]
fn opening_the_page_lists_the_codes() {
    let mut fake = start().start();
    fake.click("settings.page", "#opened", "");
    assert_eq!(fake.called_with("friends.invites").len(), 1);
    let page = words(&fake.slots["settings.page"]);
    assert!(page.contains("Friend codes \u{b7} 2"), "{page}");
    assert!(page.contains("https://discord.gg/abcDEF") && page.contains("https://discord.gg/zzz-1"), "{page}");
    assert!(page.contains("Never expires") && page.contains("Expires in") && page.contains("Used 1/5") && page.contains("Used 0"), "{page}");
    assert!(page.contains("Copy") && page.contains("Revoke all") && page.contains("Refresh"), "{page}");
    fake.keep_drawings("friend-invites");
    fake.assert_clean();
}

#[test]
fn an_empty_list_says_so() {
    let mut fake = Fake::new("friend-invites").answer("friends.invites", |_| ok(json!([]))).start();
    fake.click("settings.page", "#opened", "");
    assert!(words(&fake.slots["settings.page"]).contains("You don't have any friend codes yet"));
    fake.assert_clean();
}

#[test]
fn create_adds_a_code_toasts_and_copies() {
    let mut fake = start().start();
    fake.click("settings.page", "#opened", "");
    fake.click("settings.page", "create", "");
    assert_eq!(fake.called_with("friends.invite_create").len(), 1);
    assert!(fake.toasts.iter().any(|t| t.contains("https://discord.gg/newone")), "{:?}", fake.toasts);
    assert_eq!(fake.last("clipboard.write")["text"], "https://discord.gg/newone");
    let page = words(&fake.slots["settings.page"]);
    assert!(page.contains("Friend codes \u{b7} 3") && page.contains("NEW"), "{page}");
    fake.assert_clean();
}

#[test]
fn settings_change_the_links_and_the_copy() {
    let mut fake = start().setting("link_form", json!("short")).setting("copy_new", json!(false)).start();
    fake.click("settings.page", "#opened", "");
    let page = words(&fake.slots["settings.page"]);
    assert!(page.contains("discord.gg/abcDEF") && !page.contains("https://"), "{page}");
    fake.click("settings.page", "create", "");
    assert!(fake.called_with("clipboard.write").is_empty(), "copy_new off copies nothing");
    assert!(fake.toasts.iter().any(|t| t == "Friend code made: discord.gg/newone"), "{:?}", fake.toasts);
    fake.change(json!({ "link_form": "code", "show_uses": false, "time_style": "exact", "clock": "12h" }));
    fake.click("settings.page", "refresh", "");
    fake.click("settings.page", "copy.abcDEF", "");
    assert_eq!(fake.last("clipboard.write")["text"], "abcDEF");
    fake.assert_clean();
}

#[test]
fn the_other_settings_show() {
    let mut fake = start().setting("show_uses", json!(false)).setting("time_style", json!("exact")).setting("clock", json!("12h")).start();
    fake.click("settings.page", "#opened", "");
    let page = words(&fake.slots["settings.page"]);
    assert!(!page.contains("Used"), "{page}");
    assert!(page.contains("Expires Jan 1, 2099, 12:00:00 AM"), "{page}");
    fake.assert_clean();
}

#[test]
fn copy_a_row() {
    let mut fake = start().start();
    fake.click("settings.page", "#opened", "");
    fake.click("settings.page", "copy.zzz-1", "");
    assert_eq!(fake.last("clipboard.write")["text"], "https://discord.gg/zzz-1");
    assert!(fake.toasts.iter().any(|t| t.contains("copied")));
    fake.click("settings.page", "copy.bad id", "");
    assert_eq!(fake.called_with("clipboard.write").len(), 1, "a code Discord could not have made is not copied");
    fake.assert_clean();
}

#[test]
fn revoke_all_asks_first_and_then_clears() {
    let mut fake = start().start();
    fake.click("settings.page", "#opened", "");
    fake.click("settings.page", "revoke", "");
    assert!(fake.called_with("friends.invites_revoke").is_empty());
    assert!(words(&fake.slots["dialog"]).contains("Revoke all friend codes?"));
    fake.click("dialog", "keep", "");
    assert!(fake.called_with("friends.invites_revoke").is_empty());
    fake.click("settings.page", "revoke", "");
    fake.click("dialog", "revoke_yes", "");
    assert_eq!(fake.called_with("friends.invites_revoke").len(), 1);
    assert!(fake.toasts.iter().any(|t| t == "All friend invites have been revoked."), "{:?}", fake.toasts);
    let page = words(&fake.slots["settings.page"]);
    assert!(page.contains("Friend codes \u{b7} 0") && page.contains("You don't have any"), "{page}");
    fake.assert_clean();
}

#[test]
fn revoke_without_the_question() {
    let mut fake = start().setting("confirm_revoke", json!(false)).start();
    fake.click("settings.page", "#opened", "");
    fake.click("settings.page", "revoke", "");
    assert_eq!(fake.called_with("friends.invites_revoke").len(), 1);
    fake.assert_clean();
}

#[test]
fn the_command_revokes_at_once_when_the_question_is_off() {
    let mut fake = start().setting("confirm_revoke", json!(false)).start();
    fake.command("revoke-friend-invites", json!({}));
    assert_eq!(fake.called_with("friends.invites_revoke").len(), 1);
    fake.assert_clean();
}

#[test]
fn the_commands() {
    let mut fake = start().start();
    fake.command("view-friend-invites", json!({}));
    assert_eq!(fake.called_with("friends.invites").len(), 1);
    let dialog = words(&fake.slots["dialog"]);
    assert!(dialog.contains("Friend codes") && dialog.contains("https://discord.gg/abcDEF"), "{dialog}");
    fake.command("create-friend-invite", json!({}));
    assert!(fake.toasts.iter().any(|t| t.contains("newone")));
    assert!(words(&fake.slots["dialog"]).contains("newone"), "an open list shows the new code");
    assert_eq!(words(&fake.slots["dialog"]).matches("Friend codes").count(), 1, "the dialog names itself once: {}", words(&fake.slots["dialog"]));
    fake.command("revoke-friend-invites", json!({}));
    assert!(fake.called_with("friends.invites_revoke").is_empty(), "the command asks first while the setting is on");
    assert!(words(&fake.slots["dialog"]).contains("Revoke all friend codes?"));
    fake.click("dialog", "revoke_yes", "");
    assert_eq!(fake.called_with("friends.invites_revoke").len(), 1);
    assert!(words(&fake.slots["dialog"]).contains("You don't have any"));
    fake.assert_clean();
}

#[test]
fn waiting_answers_arrive_later() {
    let mut fake = Fake::new("friend-invites").start();
    fake.command("view-friend-invites", json!({}));
    assert!(words(&fake.slots["dialog"]).contains("Loading"));
    fake.finish("friends.invites", ok(two()));
    assert!(words(&fake.slots["dialog"]).contains("abcDEF"));
    fake.command("create-friend-invite", json!({}));
    fake.finish("friends.invite_create", ok(json!({ "code": "later1", "expires_at": null, "uses": 0, "max_uses": 0 })));
    assert!(fake.toasts.iter().any(|t| t.contains("later1")));
    fake.assert_clean();
}

#[test]
fn failures_are_quiet_but_said() {
    let mut fake = Fake::new("friend-invites")
        .setting("confirm_revoke", json!(false))
        .answer("friends.invites", |_| denied("no"))
        .answer("friends.invite_create", |_| denied("a click is needed"))
        .answer("friends.invites_revoke", |_| denied("a click is needed"))
        .start();
    fake.click("settings.page", "#opened", "");
    assert!(words(&fake.slots["settings.page"]).contains("hasn't been allowed"));
    fake.command("create-friend-invite", json!({}));
    assert!(fake.toasts.iter().any(|t| t.starts_with("Couldn't make a friend code")), "{:?}", fake.toasts);
    fake.command("revoke-friend-invites", json!({}));
    assert!(fake.toasts.iter().any(|t| t.starts_with("Couldn't revoke")), "{:?}", fake.toasts);
    fake.assert_clean();
}

#[test]
fn refresh_is_gentle() {
    let mut fake = start().start();
    fake.click("settings.page", "#opened", "");
    fake.click("settings.page", "refresh", "");
    assert_eq!(fake.called_with("friends.invites").len(), 1, "a second look inside the gap asks nothing");
}

#[test]
fn the_add_friend_page_lists_the_codes_after_refresh() {
    let mut fake = start().start();
    fake.click("friends.add", "refresh", "");
    assert_eq!(fake.called_with("friends.invites").len(), 1);
    let add = words(&fake.slots["friends.add"]);
    assert!(add.contains("https://discord.gg/abcDEF") && add.contains("Revoke all") && add.contains("Copy"), "{add}");
    fake.click("friends.add", "copy.abcDEF", "");
    assert_eq!(fake.last("clipboard.write")["text"], "https://discord.gg/abcDEF");
    fake.assert_clean();
}
