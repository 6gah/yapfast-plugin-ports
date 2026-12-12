//! Always Trust in the helper: with the switch on the plugin tells Yapfast to open masked links without
//! asking (`ui.link_options { ask_masked: false }`), and with it off it takes the ask back.
use ports_harness::Fake;
use serde_json::json;

#[test]
fn masked_links_open_without_asking_by_default() {
    let fake = Fake::new("always-trust").start();
    assert_eq!(fake.last("ui.link_options")["ask_masked"], json!(false));
    fake.assert_clean();
}

#[test]
fn turning_it_off_takes_the_ask_back_and_on_puts_it_away_again() {
    let mut fake = Fake::new("always-trust").start();
    fake.change(json!({ "domain": false }));
    assert!(fake.last("ui.link_options")["ask_masked"].is_null(), "{:?}", fake.last("ui.link_options"));
    fake.change(json!({ "domain": true }));
    assert_eq!(fake.last("ui.link_options")["ask_masked"], json!(false));
    fake.assert_clean();
}

#[test]
fn a_setting_left_off_at_the_start_never_asks_the_window_to_skip_the_question() {
    let fake = Fake::new("always-trust").setting("domain", json!(false)).start();
    assert!(fake.last("ui.link_options")["ask_masked"].is_null());
    fake.assert_clean();
}
