//! ignore-activities in the helper: the activity_pre_publish hook leaves out what the settings and the lists ignore
//! and nothing else; the page lists what was seen and takes ignores.
use ports_harness::Fake;
use serde_json::{Value, json};

fn game() -> Value {
    json!({ "type": 0, "name": "Minecraft", "application_id": "111111111111111111" })
}
fn music() -> Value {
    json!({ "type": 2, "name": "Spotify", "application_id": "222222222222222222" })
}
fn custom() -> Value {
    json!({ "type": 4, "name": "Custom Status", "state": "busy" })
}
fn kept(out: &Value) -> Option<Vec<Value>> {
    out["changed"]["activity"].as_array().cloned()
}

#[test]
fn nothing_is_left_out_by_default() {
    let mut fake = Fake::new("ignore-activities").start();
    let out = fake.activity_pre_publish(json!([game(), music(), custom()]));
    assert!(out.get("changed").is_none(), "{out}");
    fake.assert_clean();
}

#[test]
fn a_whole_kind_is_left_out_and_the_custom_status_stays() {
    let mut fake = Fake::new("ignore-activities").setting("ignore_playing", json!(true)).start();
    let out = fake.activity_pre_publish(json!([game(), music(), custom()]));
    assert_eq!(kept(&out), Some(vec![music(), custom()]), "{out}");
    let mut all = Fake::new("ignore-activities").setting("ignore_playing", json!(true)).setting("ignore_listening", json!(true)).start();
    assert_eq!(kept(&all.activity_pre_publish(json!([game(), music(), custom()]))), Some(vec![custom()]));
}

#[test]
fn one_app_is_left_out_and_the_whitelist_saves_it() {
    let ignored = json!([{ "key": "111111111111111111", "name": "Minecraft" }]);
    let mut fake = Fake::new("ignore-activities").stored("ignored", ignored.clone()).start();
    assert_eq!(kept(&fake.activity_pre_publish(json!([game(), music()]))), Some(vec![music()]));
    let mut saved = Fake::new("ignore-activities").stored("ignored", ignored).stored("filter", json!([{ "key": "111111111111111111", "name": "" }])).start();
    assert!(saved.activity_pre_publish(json!([game(), music()])).get("changed").is_none(), "whitelist mode keeps a filter-list app");
}

#[test]
fn blacklist_mode_ignores_the_filter_list() {
    let mut fake = Fake::new("ignore-activities").setting("list_mode", json!("blacklist")).stored("filter", json!([{ "key": "222222222222222222", "name": "" }])).start();
    assert_eq!(kept(&fake.activity_pre_publish(json!([game(), music()]))), Some(vec![game()]));
}

#[test]
fn a_game_without_an_id_is_matched_by_its_name() {
    let mut fake = Fake::new("ignore-activities").stored("ignored", json!([{ "key": "minecraft", "name": "Minecraft" }])).start();
    let detected = json!({ "type": 0, "name": "Minecraft" });
    assert_eq!(kept(&fake.activity_pre_publish(json!([detected]))), Some(vec![]));
}

#[test]
fn seen_apps_are_listed_and_can_be_ignored_from_the_page() {
    let mut fake = Fake::new("ignore-activities").start();
    fake.activity_pre_publish(json!([game()]));
    fake.tick("seen");
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("Minecraft") && page.contains("seen.0.ignore"), "{page}");
    fake.click("settings.page", "seen.0.ignore", "");
    assert_eq!(kept(&fake.activity_pre_publish(json!([game()]))), Some(vec![]));
    fake.assert_clean();
}
