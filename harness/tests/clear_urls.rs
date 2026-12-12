//! ClearURLs in the real helper: a draft's links are cleaned on the way out and
//! on an edit, every setting does what it says, the page tests a link, and a
//! scope picks where it works.

use ports_harness::{Fake, http_text, ok, pending};
use serde_json::{Value, json};

const ROOM: &str = "discord:10:11";
const OTHER: &str = "discord:20:21";

fn fake() -> Fake {
    Fake::new("clear-urls")
        .answer("http.fetch", |_| http_text(200, RULES))
        .answer("rooms.list", |_| ok(json!([{ "id": ROOM, "name": "general", "network": "discord", "server": "10" }, { "id": OTHER, "name": "memes", "network": "discord", "server": "20" }])))
        .answer("servers.list", |_| pending("later"))
        .start()
}

fn body(outcome: &Value) -> String {
    outcome["changed"]["draft"]["body"].as_str().unwrap_or_default().to_owned()
}

/// A snapshot of ClearURLs' data.min.json, what the plugin fetches at start.
pub const RULES: &str = include_str!("../../plugins/clear-urls/rules.json");

const DIRTY: &str = "see https://example.com/a?id=7&ga_source=x&srsltid=1 ok";

#[test]
fn it_starts_with_no_settings_and_cleans_what_goes_out() {
    let mut fake = fake();
    assert_eq!(body(&fake.send(ROOM, DIRTY)), "see https://example.com/a?id=7 ok");
    assert_eq!(fake.send(ROOM, "no links"), json!("unchanged"));
    assert_eq!(fake.send(ROOM, "https://example.com/a?id=7"), json!("unchanged"));
    assert!(fake.toasts.is_empty() && fake.notices.is_empty(), "nothing said unasked");
    assert!(fake.called_with("messages.send").is_empty());
    fake.assert_clean();
}

#[test]
fn the_send_and_edit_switches() {
    let mut fake = fake();
    let edit = |fake: &mut Fake| fake.hook("message_pre_edit", json!({ "draft": { "room": ROOM, "body": DIRTY, "attachments": [] } }));
    assert_eq!(body(&edit(&mut fake)), "see https://example.com/a?id=7 ok");
    fake.change(json!({ "edits": false }));
    assert_eq!(edit(&mut fake), json!("unchanged"));
    assert!(body(&fake.send(ROOM, DIRTY)).contains("id=7 ok"), "sends still clean");
}

#[test]
fn what_yapfast_already_removes_is_left_to_it() {
    let mut fake = fake();
    // Settings > Messages "Remove tracking from links you send" takes these out itself.
    for built_in in ["https://example.com/a?utm_source=x&fbclid=1&gclid=2&msclkid=3&mkt_tok=4", "https://www.youtube.com/watch?v=1&_hsenc=2&yclid=3"] {
        assert_eq!(fake.send(ROOM, built_in), json!("unchanged"), "{built_in}");
    }
    // Matching anywhere in a name (Vencord's), ClearURLs' own igsh rule also takes igshid out.
    assert_eq!(body(&fake.send(ROOM, "https://instagram.com/p/1?igshid=2")), "https://instagram.com/p/1");
    // The rest of ClearURLs' generic list is this plugin's.
    assert_eq!(body(&fake.send(ROOM, "https://example.com/a?mc_tc=1&utm_source=x&_gl=2&id=7")), "https://example.com/a?utm_source=x&id=7");
    let out = fake.command("clean-url", json!({ "url": "https://example.com/a?fbclid=1" }));
    assert_eq!(out["notice"]["text"], "Nothing to remove: https://example.com/a?fbclid=1");
    let manifest = include_str!("../../plugins/clear-urls/yapfast-plugin.json");
    assert!(!manifest.contains("\"key\": \"send\""), "no second 'clean links I send' switch");
}

#[test]
fn code_is_left_alone_unless_asked() {
    let mut fake = fake();
    let text = "`https://example.com/?ga_source=x` https://example.com/?ga_source=x";
    assert_eq!(body(&fake.send(ROOM, text)), "`https://example.com/?ga_source=x` https://example.com/");
    fake.change(json!({ "skip_code": false }));
    assert_eq!(body(&fake.send(ROOM, text)), "`https://example.com/` https://example.com/");
}

#[test]
fn referral_redirect_and_repair_switches() {
    let mut fake = fake();
    let amazon = "https://www.amazon.com/dp/B000?tag=friend-20&qid=1";
    assert_eq!(body(&fake.send(ROOM, amazon)), "https://www.amazon.com/dp/B000?tag=friend-20");
    fake.change(json!({ "referral": true }));
    assert_eq!(body(&fake.send(ROOM, amazon)), "https://www.amazon.com/dp/B000");
    let bounce = "https://www.google.com/url?q=https%3A%2F%2Fexample.org%2Fa&sa=D";
    assert_eq!(body(&fake.send(ROOM, bounce)), "https://www.google.com/url?q=https%3A%2F%2Fexample.org%2Fa", "off by default: still the redirect (its own sa= goes)");
    fake.change(json!({ "redirects": true }));
    assert_eq!(body(&fake.send(ROOM, bounce)), "https://example.org/a");
    assert_eq!(body(&fake.send(ROOM, "https://youtu.be/abc&t=5&si=zz")), "https://youtu.be/abc?t=5");
    fake.change(json!({ "repair": false }));
    assert_eq!(fake.send(ROOM, "https://example.com/a?x=1?ga_source=2"), json!("unchanged"), "no repair: the stray ? stays in the parameter's value");
}

#[test]
fn sites_keeps_and_custom_rules() {
    let mut fake = fake();
    fake.change(json!({
        "skip_sites": [{ "site": "example.com", "on": true }, { "site": "shop.test", "on": false }],
        "keep": [{ "site": "", "param": "srsltid", "regex": false, "on": true }],
        "custom": [{ "site": "shop.test", "param": "sess.*", "regex": true, "on": true }, { "site": "", "param": "off", "regex": false, "on": false }],
    }));
    assert_eq!(fake.send(ROOM, DIRTY), json!("unchanged"), "a skipped site");
    assert_eq!(body(&fake.send(ROOM, "https://other.org/a?ga_source=x&srsltid=1")), "https://other.org/a?srsltid=1", "kept");
    assert_eq!(body(&fake.send(ROOM, "https://shop.test/a?session=1&off=2&q=3")), "https://shop.test/a?off=2&q=3", "own rule on; the off row and the off site are ignored");
    fake.assert_clean();
}

#[test]
fn notify_says_so_when_asked() {
    let mut fake = fake();
    fake.send(ROOM, DIRTY);
    assert!(fake.toasts.is_empty());
    fake.change(json!({ "notify": true }));
    fake.send(ROOM, DIRTY);
    assert_eq!(fake.toasts.last().unwrap(), "Cleaned a link");
    fake.send(ROOM, &format!("{DIRTY} {DIRTY}"));
    assert_eq!(fake.toasts.last().unwrap(), "Cleaned 2 links");
}

#[test]
fn the_page_tests_a_link_and_picks_where_it_works() {
    let mut fake = fake();
    fake.finish("servers.list", ok(json!([{ "id": "10", "name": "Fox Den", "muted": false }, { "id": "20", "name": "Memes", "muted": false }])));
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("settings_form") && page.contains("Cleaning") && page.contains("Try a link") && page.contains("None yet, so links are cleaned everywhere."), "{page}");
    assert!(!page.contains("Result"), "no result before a test");
    fake.set_widget("settings.page", "test", "https://example.com/a?ga_source=x&b=1", "");
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("https://example.com/a?b=1") && page.contains("Removed: ga_source"), "{page}");
    fake.set_widget("settings.page", "test", "https://example.com/a", "");
    assert!(fake.slots["settings.page"].to_string().contains("Nothing to remove."));
    // Everywhere except Fox Den.
    fake.set_widget("settings.page", "scope.pick.servers", "Fox Den", "");
    fake.click("settings.page", "scope.add.servers", "");
    assert_eq!(fake.send(ROOM, DIRTY), json!("unchanged"));
    assert!(body(&fake.send(OTHER, DIRTY)).contains("id=7 ok"));
    // Only in Fox Den.
    fake.set_widget("settings.page", "scope.mode", "Only in these", "");
    assert!(body(&fake.send(ROOM, DIRTY)).contains("id=7 ok"));
    assert_eq!(fake.send(OTHER, DIRTY), json!("unchanged"));
    fake.keep_drawings("clear-urls");
    fake.assert_clean();
}

#[test]
fn the_command_is_a_dry_run() {
    let mut fake = fake();
    let out = fake.command("clean-url", json!({ "url": "https://example.com/a?ga_source=x" }));
    assert_eq!(out["notice"]["text"], "Would send: https://example.com/a");
    let out = fake.command("clean-url", json!({ "url": "https://example.com/a" }));
    assert_eq!(out["notice"]["text"], "Nothing to remove: https://example.com/a");
    assert!(fake.called_with("messages.send").is_empty());
}

#[test]
fn the_rules_are_fetched_at_start_from_the_originals_address_and_nothing_is_cleaned_without_them() {
    let fake = fake();
    assert_eq!(fake.called_with("http.fetch").len(), 1);
    assert_eq!(fake.last("http.fetch")["url"], "https://raw.githubusercontent.com/ClearURLs/Rules/master/data.min.json");
    let mut offline = Fake::new("clear-urls").answer("http.fetch", |_| ports_harness::denied("offline")).start();
    assert_eq!(offline.send(ROOM, DIRTY), json!("unchanged"));
    assert!(offline.slots["settings.page"].to_string().contains("could not be fetched"));
}

#[test]
fn a_rule_matches_anywhere_in_a_name_unless_whole_names_are_asked_for() {
    let mut fake = fake();
    let link = "https://www.google.com/search?q=cats&height=3&ei=XYZ";
    assert_eq!(body(&fake.send(ROOM, link)), "https://www.google.com/search?q=cats", "as Vencord's: ei is found inside height");
    fake.change(json!({ "whole_name": true }));
    assert_eq!(body(&fake.send(ROOM, link)), "https://www.google.com/search?q=cats&height=3");
}
