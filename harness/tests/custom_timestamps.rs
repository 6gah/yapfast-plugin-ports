//! custom-timestamps in the helper: the four patterns reach `ui.time_options`
//! (a day's own, else the one for every day, else the preset's), a change is
//! sent again, nothing set takes the patterns back, and the page previews them.
use ports_harness::{Fake, ok};
use serde_json::json;

fn start(settings: &[(&str, serde_json::Value)]) -> Fake {
    let mut fake = Fake::new("custom-timestamps").answer("app.locale", |_| ok(json!({ "locale": "en-GB", "time_zone": "Europe/London", "utc_offset_minutes": 60 })));
    for (key, value) in settings {
        fake = fake.setting(key, value.clone());
    }
    fake.start()
}

#[test]
fn starts_with_no_settings_and_keeps_yapfasts_times() {
    let fake = start(&[]);
    // Nothing set: no pattern is given, the page says so.
    assert!(fake.time_options.as_ref().map_or(true, |o| o.as_object().is_none_or(|m| m.is_empty())), "{:?}", fake.time_options);
    assert!(fake.slots["settings.page"].to_string().contains("Yapfast's own"));
    fake.assert_clean();
}

#[test]
fn a_preset_gives_every_day_a_pattern() {
    let fake = start(&[("preset", json!("calendar24"))]);
    let options = fake.time_options.clone().expect("patterns sent");
    assert_eq!(options["same_day"], "[Today at] HH:mm");
    assert_eq!(options["last_day"], "[Yesterday at] HH:mm");
    assert_eq!(options["last_week"], "[Last] dddd [at] HH:mm");
    assert_eq!(options["other"], "DD/MM/YYYY");
    fake.assert_clean();
}

#[test]
fn own_pattern_beats_every_day_beats_preset() {
    let fake = start(&[("preset", json!("iso")), ("every_day", json!("HH:mm:ss")), ("same_day", json!("[Today at] h:mm A"))]);
    let options = fake.time_options.clone().unwrap();
    assert_eq!(options["same_day"], "[Today at] h:mm A");
    for day in ["last_day", "last_week", "other"] {
        assert_eq!(options[day], "HH:mm:ss", "{day}");
    }
    // Only one day set on top of Yapfast's own: the others are left out.
    let fake = start(&[("other", json!("YYYY-MM-DD"))]);
    let options = fake.time_options.clone().unwrap();
    assert_eq!(options, json!({ "other": "YYYY-MM-DD" }));
    fake.assert_clean();
}

#[test]
fn changing_a_setting_sends_the_patterns_again_and_clearing_takes_them_back() {
    let mut fake = start(&[("every_day", json!("HH:mm"))]);
    assert_eq!(fake.time_options.clone().unwrap()["same_day"], "HH:mm");
    fake.change(json!({ "every_day": "h:mm a" }));
    assert_eq!(fake.time_options.clone().unwrap()["other"], "h:mm a");
    fake.change(json!({ "every_day": "" }));
    assert!(fake.time_options.as_ref().map_or(true, |o| o.as_object().is_none_or(|m| m.is_empty())), "{:?}", fake.time_options);
    fake.assert_clean();
}

#[test]
fn long_or_multi_line_patterns_are_cut_to_what_yapfast_takes() {
    let fake = start(&[("same_day", json!("HH:mm\nignored")), ("other", json!("Y".repeat(100)))]);
    let options = fake.time_options.clone().unwrap();
    assert_eq!(options["same_day"], "HH:mm");
    assert_eq!(options["other"].as_str().unwrap().len(), 64);
    fake.assert_clean();
}

#[test]
fn the_page_previews_each_day() {
    let fake = start(&[("every_day", json!("[at] YYYY"))]);
    let page = fake.slots["settings.page"].to_string();
    for label in ["Today", "Yesterday", "Three days ago", "A year ago"] {
        assert!(page.contains(label), "{page}");
    }
    assert!(page.contains("at 20"), "{page}");
    fake.assert_clean();
}
