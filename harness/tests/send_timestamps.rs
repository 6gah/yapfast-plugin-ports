//! Send Timestamps in the helper: typed times become timestamps on their way
//! out, the composer button opens a picker whose Insert and Copy do what they
//! say, and every setting changes what it promises.
//!
//! The fake's clock is 2026-01-01 00:00 UTC and its computer is an hour east of
//! UTC (the `app.locale` answer), so it is 01:00 on 1 January there.
use ports_harness::{Fake, ok, words};
use serde_json::{Value, json};

const ROOM: &str = "discord:10:11";
/// 2026-01-01 00:00 local, as the fake's computer counts it.
const MIDNIGHT: i64 = 1_767_225_600 - 3600;

fn fake_with(settings: &[(&str, Value)]) -> Fake {
    let mut builder = Fake::new("send-timestamps")
        .answer("app.locale", |_| ok(json!({ "locale": "en-GB", "utc_offset_minutes": 60 })));
    for (key, value) in settings {
        builder = builder.setting(key, value.clone());
    }
    builder.start()
}

fn fake() -> Fake {
    fake_with(&[])
}

fn sent(fake: &mut Fake, body: &str) -> String {
    let outcome = fake.send(ROOM, body);
    outcome["changed"]["draft"]["body"].as_str().map_or_else(|| "unchanged".to_owned(), str::to_owned)
}

fn local(hours: i64, minutes: i64) -> i64 {
    MIDNIGHT + hours * 3600 + minutes * 60
}

fn dialog(fake: &Fake) -> String {
    words(&fake.slots["dialog"])
}

#[test]
fn it_starts_with_no_settings_and_changes_nothing_unasked() {
    let mut fake = fake();
    let button = fake.slots["composer"].to_string();
    assert!(button.contains(r#""icon":"calendar""#) && button.contains("Insert timestamp"), "{button}");
    assert!(fake.slots.contains_key("settings.page"));
    assert_eq!(sent(&mut fake, "no times here"), "unchanged");
    // Plain times are off until asked for.
    assert_eq!(sent(&mut fake, "at 5pm, 17.11.2003, in 5 min"), "unchanged");
    assert!(fake.toasts.is_empty() && fake.notices.is_empty() && !fake.slots.contains_key("dialog"));
    fake.assert_clean();
}

#[test]
fn vencords_backtick_times_are_timestamps() {
    let mut fake = fake();
    assert_eq!(sent(&mut fake, "see you `18:30`!"), format!("see you <t:{}:t>!", local(18, 30)));
    assert_eq!(sent(&mut fake, "`6:30 PM` and `6:30pm`"), format!("<t:{0}:t> and <t:{0}:t>", local(18, 30)));
    assert_eq!(sent(&mut fake, "`12:00 AM`"), format!("<t:{}:t>", local(0, 0) + 86_400), "midnight passed: tomorrow's");
    // Not times: sent as written, backticks and all.
    for kept in ["`0:13PM`", "`25:00`", "`12:60`", "12:30 without ticks"] {
        assert_eq!(sent(&mut fake, kept), "unchanged", "{kept}");
    }
    fake.assert_clean();
}

#[test]
fn the_switch_and_the_rolling_follow_their_settings() {
    let mut fake = fake_with(&[("roll_backtick", json!(false))]);
    assert_eq!(sent(&mut fake, "`00:30`"), format!("<t:{}:t>", local(0, 30)), "kept on today");
    let mut off = fake_with(&[("replace_message_contents", json!(false))]);
    assert_eq!(sent(&mut off, "`18:30`"), "unchanged");
    // The style setting picks the format letter.
    let mut long = fake_with(&[("style", json!("long"))]);
    assert_eq!(sent(&mut long, "`18:30`"), format!("<t:{}:T>", local(18, 30)));
    let mut relative = fake_with(&[("style", json!("relative"))]);
    assert_eq!(sent(&mut relative, "`18:30`"), format!("<t:{}:R>", local(18, 30)));
}

#[test]
fn plain_shortcuts_are_opt_in_and_each_has_its_switch() {
    let mut fake = fake_with(&[("plain_shortcuts", json!(true))]);
    assert_eq!(sent(&mut fake, "at 5pm"), format!("at <t:{}:t>", local(17, 0)));
    assert_eq!(sent(&mut fake, "on 17.11.2003"), format!("on <t:{}:d>", date_offset(2003, 11, 17)));
    assert_eq!(sent(&mut fake, "2003-11-17 17:30"), format!("<t:{}:s>", local_at(2003, 11, 17, 17, 30)));
    assert_eq!(sent(&mut fake, "in 5 min"), format!("<t:{}:R>", 1_767_225_600 + 300));
    assert_eq!(sent(&mut fake, "3 days ago"), format!("<t:{}:R>", 1_767_225_600 - 3 * 86_400));
    // Code, links and mentions stay as typed; a backslash keeps one.
    assert_eq!(sent(&mut fake, "`abc 17:30` <@1> https://x.y/17:30 \\5pm"), "`abc 17:30` <@1> https://x.y/17:30 5pm");
    // A plain time that has passed stays on today unless asked.
    assert_eq!(sent(&mut fake, "at 00:30"), format!("at <t:{}:t>", local(0, 30)));
    let mut tomorrow = fake_with(&[("plain_shortcuts", json!(true)), ("roll_plain", json!(true))]);
    assert_eq!(sent(&mut tomorrow, "at 00:30"), format!("at <t:{}:t>", local(0, 30) + 86_400));

    let mut no_times = fake_with(&[("plain_shortcuts", json!(true)), ("plain_times", json!(false))]);
    assert_eq!(sent(&mut no_times, "at 5pm, 17.11.2003 17:30"), format!("at 5pm, <t:{}:d> 17:30", date_offset(2003, 11, 17)));
    let mut no_dates = fake_with(&[("plain_shortcuts", json!(true)), ("plain_dates", json!(false))]);
    assert_eq!(sent(&mut no_dates, "17.11.2003"), "unchanged");
    let mut no_relative = fake_with(&[("plain_shortcuts", json!(true)), ("plain_relative", json!(false))]);
    assert_eq!(sent(&mut no_relative, "in 5 min"), "unchanged");
    // Only the plain shortcuts: backticks off.
    let mut only_plain = fake_with(&[("plain_shortcuts", json!(true)), ("replace_message_contents", json!(false))]);
    assert_eq!(sent(&mut only_plain, "`17:30` 5pm"), format!("`17:30` <t:{}:t>", local(17, 0)));
}

fn date_offset(y: i64, m: i64, d: i64) -> i64 {
    local_at(y, m, d, 0, 0)
}

/// A local calendar time of the fake's computer (UTC+1), as seconds.
fn local_at(y: i64, m: i64, d: i64, h: i64, min: i64) -> i64 {
    let (yy, mm) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let era = yy.div_euclid(400);
    let yoe = yy - era * 400;
    let doy = (153 * mm + 2) / 5 + d - 1;
    let days = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468;
    days * 86_400 + h * 3600 + min * 60 - 3600
}

#[test]
fn dates_follow_their_order_year_and_style_settings() {
    let month_first = &[("plain_shortcuts", json!(true)), ("date_order", json!("month"))];
    let mut fake = fake_with(month_first);
    assert_eq!(sent(&mut fake, "11/17/2003"), format!("<t:{}:d>", date_offset(2003, 11, 17)));
    let mut yearless = fake_with(&[("plain_shortcuts", json!(true))]);
    assert_eq!(sent(&mut yearless, "17.11."), format!("<t:{}:d>", date_offset(2026, 11, 17)));
    let mut no_year = fake_with(&[("plain_shortcuts", json!(true)), ("yearless_dates", json!(false))]);
    assert_eq!(sent(&mut no_year, "v 17.11."), "unchanged");
    let mut long = fake_with(&[("plain_shortcuts", json!(true)), ("style", json!("long"))]);
    assert_eq!(sent(&mut long, "2003-11-17"), format!("<t:{}:D>", date_offset(2003, 11, 17)));
    assert_eq!(sent(&mut long, "2003-11-17 17:30"), format!("<t:{}:F>", local_at(2003, 11, 17, 17, 30)));
    // Impossible dates and times are sent as typed.
    assert_eq!(sent(&mut long, "31.02.2003 and 25:00"), "unchanged");
}

#[test]
fn edits_follow_their_switch() {
    let edit = |fake: &mut Fake| {
        fake.hook("message_pre_edit", json!({ "draft": { "room": ROOM, "body": "`18:30`", "attachments": [] } }))
    };
    let mut fake = fake();
    assert_eq!(edit(&mut fake)["changed"]["draft"]["body"], format!("<t:{}:t>", local(18, 30)));
    let mut off = fake_with(&[("apply_to_edits", json!(false))]);
    assert_eq!(edit(&mut off), json!("unchanged"));
    assert_eq!(sent(&mut off, "`18:30`"), format!("<t:{}:t>", local(18, 30)), "sends still convert");
}

#[test]
fn a_failed_locale_call_is_quiet_and_uses_utc() {
    let mut fake = Fake::new("send-timestamps").answer("app.locale", |_| ports_harness::denied("no")).start();
    assert_eq!(sent(&mut fake, "`18:30`"), format!("<t:{}:t>", 1_767_225_600 + 18 * 3600 + 1800));
    fake.assert_clean();
}

#[test]
fn the_button_opens_the_picker_and_insert_writes_the_timestamp() {
    let mut fake = fake();
    fake.click("composer", "open", ROOM);
    let first = dialog(&fake);
    assert!(first.contains("Timestamp Picker") && first.contains("2026-01-01") && first.contains("01:00"), "{first}");
    // Vencord starts on f, the long date with the short time.
    assert!(first.contains(&format!("<t:{}:f>", 1_767_225_600)), "{first}");
    assert!(first.contains("1 January 2026 01:00") && first.contains("a few seconds ago"), "{first}");
    // The review's picture of the picker: composer button, dialog and page together.
    fake.keep_drawings("send-timestamps");
    fake.set_widget("dialog", "date", "2026-12-24", "");
    fake.set_widget("dialog", "time", "6:30 pm", "");
    fake.click("dialog", "fmt.R", "");
    let moment = local_at(2026, 12, 24, 18, 30);
    assert!(dialog(&fake).contains(&format!("<t:{moment}:R>")), "{}", dialog(&fake));
    fake.click("dialog", "fmt.T", "");
    fake.click("dialog", "insert", "");
    assert_eq!(fake.last("composer.insert"), json!({ "room": ROOM, "text": format!("<t:{moment}:T> ") }));
    assert!(!fake.slots.contains_key("dialog"), "the dialog closes after Insert");
    assert!(fake.toasts.is_empty());
    fake.assert_clean();
}

#[test]
fn copy_keeps_the_dialog_and_the_quick_buttons_move_the_moment() {
    let mut fake = fake();
    fake.click("composer", "open", ROOM);
    fake.click("dialog", "q.hour", "");
    fake.click("dialog", "q.day", "");
    fake.click("dialog", "q.week", "");
    let moved = 1_767_225_600 + 3600 + 86_400 + 7 * 86_400;
    assert!(dialog(&fake).contains(&format!("<t:{moved}:f>")), "{}", dialog(&fake));
    fake.click("dialog", "copy", "");
    assert_eq!(fake.last("clipboard.write"), json!({ "text": format!("<t:{moved}:f>") }));
    assert_eq!(fake.toasts, ["Copied"]);
    assert!(fake.slots.contains_key("dialog") && fake.called_with("composer.insert").is_empty());
    fake.click("dialog", "q.now", "");
    assert!(dialog(&fake).contains(&format!("<t:{}:f>", 1_767_225_600)));
}

#[test]
fn unreadable_fields_say_so_and_stand_in_for_now() {
    let mut fake = fake();
    fake.click("composer", "open", ROOM);
    fake.set_widget("dialog", "date", "someday", "");
    fake.set_widget("dialog", "time", "25:99", "");
    let page = dialog(&fake);
    assert!(page.contains("The date isn't one Yapfast can read") && page.contains("The time isn't one Yapfast can read"), "{page}");
    assert!(page.contains(&format!("<t:{}:f>", 1_767_225_600)), "now stands in: {page}");
    // Cleared fields are Vencord's empty field: now, with no complaint.
    fake.set_widget("dialog", "date", "", "");
    fake.set_widget("dialog", "time", "", "");
    assert!(!dialog(&fake).contains("isn't one Yapfast can read"));
}

#[test]
fn the_picker_settings_change_what_it_offers() {
    let mut fake = fake_with(&[
        ("start_at", json!("hour")),
        ("default_format", json!("D")),
        ("extra_formats", json!(false)),
        ("show_raw", json!(false)),
        ("add_space", json!(false)),
    ]);
    fake.click("composer", "open", ROOM);
    let picker = dialog(&fake);
    assert!(picker.contains("02:00"), "the next full hour: {picker}");
    assert!(!picker.contains("fmt.s") && !picker.contains("Raw Markdown"), "{picker}");
    let tree = fake.slots["dialog"].to_string();
    assert!(!tree.contains(r#""fmt.s""#) && !tree.contains(r#""fmt.S""#) && tree.contains(r#""fmt.D""#), "{tree}");
    fake.click("dialog", "insert", "");
    assert_eq!(fake.last("composer.insert"), json!({ "room": ROOM, "text": format!("<t:{}:D>", 1_767_225_600 + 3600) }));

    let mut tomorrow = fake_with(&[("start_at", json!("tomorrow")), ("default_format", json!("s"))]);
    tomorrow.click("composer", "open", ROOM);
    let page = dialog(&tomorrow);
    assert!(page.contains("2026-01-02") && page.contains("Raw Markdown"), "{page}");
    // A default format that the switches hide falls back to f.
    let mut hidden = fake_with(&[("default_format", json!("S")), ("extra_formats", json!(false))]);
    hidden.click("composer", "open", ROOM);
    assert!(dialog(&hidden).contains(&format!("<t:{}:f>", 1_767_225_600)));
}

#[test]
fn month_first_reads_the_pickers_date_field_too() {
    let mut fake = fake_with(&[("date_order", json!("month"))]);
    fake.click("composer", "open", ROOM);
    fake.set_widget("dialog", "date", "12/24/2026", "");
    fake.set_widget("dialog", "time", "18:30", "");
    fake.click("dialog", "insert", "");
    assert_eq!(fake.last("composer.insert")["text"], format!("<t:{}:f> ", local_at(2026, 12, 24, 18, 30)));
}

#[test]
fn the_menu_row_and_the_keybind_open_it_and_the_button_can_go() {
    let mut fake = fake();
    fake.menu("picker", "discord:20:21");
    fake.click("dialog", "insert", "");
    assert_eq!(fake.last("composer.insert")["room"], "discord:20:21");
    fake.event("room_selected", Some(ROOM), None, true, json!({ "id": ROOM, "name": "general" }));
    fake.input(json!({ "kind": "keybind", "action": "picker" }));
    fake.click("dialog", "insert", "");
    assert_eq!(fake.last("composer.insert")["room"], ROOM);
    let manifest: Value = serde_json::from_str(include_str!("../../plugins/send-timestamps/yapfast-plugin.json")).unwrap();
    let menu = &manifest["menus"][0];
    assert!(menu["target"] == "composer" && menu["icon"] == "calendar" && menu["when"]["setting"]["setting"] == "composer_menu");
    assert_eq!(manifest["keybinds"][0]["action"], "picker");

    let gone = fake_with(&[("show_button", json!(false))]);
    assert!(!gone.slots.contains_key("composer"), "{:?}", gone.slots.get("composer"));
}

#[test]
fn insert_with_no_conversation_says_so() {
    let mut fake = fake();
    fake.input(json!({ "kind": "keybind", "action": "picker" }));
    fake.click("dialog", "insert", "");
    assert_eq!(fake.toasts, ["Open a conversation to insert it into"]);
    assert!(fake.called_with("composer.insert").is_empty());
}

#[test]
fn the_page_tries_things_and_spells_them_out() {
    let mut fake = fake();
    let page = words(&fake.slots["settings.page"]);
    assert!(page.contains("Try it") && page.contains("`12:00`") && page.contains("`0:13PM`") && page.contains("sent as written"), "{page}");
    assert!(page.contains("Typed shortcuts") && page.contains("Reading dates") && page.contains("Timestamp picker"), "{page}");
    fake.set_widget("settings.page", "try", "meet `18:30`", "");
    let tried = words(&fake.slots["settings.page"]);
    assert!(tried.contains("meet 18:30"), "the timestamp spelled out in its reader's words: {tried}");
}
