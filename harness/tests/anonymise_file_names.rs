//! Anonymise File Names in the helper: the upload hook renames each file as the
//! settings say, in the places the list picks, and the button, menu rows,
//! commands and keybinds turn it on and off.
use ports_harness::{Fake, ok, pending, words};
use serde_json::{Value, json};

const ROOM: &str = "discord:10:11";
const OTHER: &str = "discord:20:21";
const DM: &str = "discord:@me:30";

fn rooms() -> Value {
    ok(json!([
        { "id": ROOM, "name": "general", "network": "discord", "server": "10" },
        { "id": OTHER, "name": "memes", "network": "discord", "server": "20" },
        { "id": DM, "name": "Ann", "network": "discord", "dm": true }
    ]))
}

fn fake() -> Fake {
    Fake::new("anonymise-file-names")
        .answer("rooms.list", |_| rooms())
        .answer("servers.list", |_| pending("later"))
        .answer("app.locale", |_| ok(json!({ "locale": "en-GB", "utc_offset_minutes": 120 })))
        .start()
}

fn open(fake: &mut Fake, room: &str, name: &str) {
    fake.event("room_selected", Some(room), None, true, json!({ "id": room, "name": name }));
}

/// The name a file goes up under, or the same name if the plugin left it.
fn sent(fake: &mut Fake, room: &str, name: &str) -> String {
    let outcome = fake.upload(room, name, 4096, 1);
    outcome["changed"]["attachment"]["name"].as_str().unwrap_or(name).to_owned()
}

fn last_set(fake: &Fake, key: &str) -> Value {
    fake.called_with("settings.set").iter().rev().find(|call| call["key"] == key).map(|call| call["value"].clone()).unwrap_or(Value::Null)
}

fn button(fake: &Fake) -> String {
    fake.slots.get("composer").map(|tree| tree.to_string()).unwrap_or_default()
}

const READABLE: &str = "0123456789bdfhjkmnpqrstvwxz";

#[test]
fn it_starts_with_no_settings_and_renames_with_seven_random_characters() {
    let mut fake = fake();
    open(&mut fake, ROOM, "general");
    let outcome = fake.upload(ROOM, "me at the beach.JPG", 4096, 1);
    let attachment = &outcome["changed"]["attachment"];
    let name = attachment["name"].as_str().expect("renamed");
    assert!(name.ends_with(".JPG") && name.len() == 11 && name[..7].chars().all(|c| READABLE.contains(c)), "{name}");
    assert_eq!(attachment["room"], ROOM);
    assert_eq!(attachment["bytes"], 4096, "only the name changes");
    assert_eq!(attachment["upload"], 1);
    let again = sent(&mut fake, ROOM, "me at the beach.JPG");
    assert_ne!(name, again, "each file its own name");
    assert_eq!(sent(&mut fake, ROOM, "backup.tar.gz")[7..].to_owned(), ".tar.gz");
    assert!(sent(&mut fake, ROOM, "README").len() == 7, "no extension, none added");
    assert!(fake.toasts.is_empty() && fake.notices.is_empty(), "nothing said unasked");
    fake.keep_drawings("anonymise-file-names");
    fake.assert_clean();
}

#[test]
fn the_master_switch_leaves_files_alone() {
    let mut fake = fake();
    fake.change(json!({ "anonymise": false }));
    assert_eq!(fake.upload(ROOM, "a.png", 1, 1), json!("unchanged"));
    fake.change(json!({ "anonymise": true }));
    assert_ne!(fake.upload(ROOM, "a.png", 1, 2), json!("unchanged"));
    fake.assert_clean();
}

#[test]
fn every_method_names_as_promised() {
    let mut fake = fake();
    fake.change(json!({ "method": "consistent", "consistent_name": "image" }));
    assert_eq!(sent(&mut fake, ROOM, "x.png"), "image.png");
    assert_eq!(sent(&mut fake, ROOM, "y.tar.xz"), "image.tar.xz");
    fake.change(json!({ "method": "timestamp" }));
    let stamp = sent(&mut fake, ROOM, "x.png");
    assert!(stamp.ends_with(".png") && stamp[..stamp.len() - 4].chars().all(|c| c.is_ascii_digit()) && stamp.len() == 17, "{stamp}");
    let next = sent(&mut fake, ROOM, "x.png");
    assert!(next > stamp, "two in a moment still differ: {stamp} {next}");
    fake.change(json!({ "method": "date", "date_format": "YYYY-MM-DD_HH-mm-ss-SSS" }));
    let date = sent(&mut fake, ROOM, "x.png");
    assert!(date.starts_with("2026-") && date.ends_with(".png") && date.len() == 27, "{date}");
    fake.change(json!({ "date_format": "DD.MM.YYYY" }));
    assert_eq!(sent(&mut fake, ROOM, "x.png").len(), 14);
    fake.change(json!({ "method": "random", "random_length": 20, "random_chars": "digits" }));
    let digits = sent(&mut fake, ROOM, "x.png");
    assert!(digits.len() == 24 && digits[..20].chars().all(|c| c.is_ascii_digit()), "{digits}");
    fake.change(json!({ "random_length": 12, "random_chars": "hex", "case": "upper" }));
    let hex = sent(&mut fake, ROOM, "x.png");
    assert!(hex[..12].chars().all(|c| "0123456789ABCDEF".contains(c)), "{hex}");
    fake.change(json!({ "random_chars": "mixed", "case": "keep", "random_length": 40 }));
    let mixed = sent(&mut fake, ROOM, "x.png");
    assert!(mixed[..40].chars().all(|c| c.is_ascii_alphanumeric()) && mixed[..40].chars().any(|c| c.is_ascii_uppercase()), "{mixed}");
    fake.assert_clean();
}

#[test]
fn the_date_is_written_in_your_zone() {
    let mut fake = fake();
    fake.change(json!({ "method": "date", "date_format": "YYYY-MM-DD HH:mm" }));
    // The harness clock is 2026-01-01 00:00 UTC; the zone answered is UTC+2 (the colon is not allowed in a name).
    assert_eq!(sent(&mut fake, ROOM, "x.png"), "2026-01-01 02_00.png");
    fake.assert_clean();
}

#[test]
fn the_pattern_prefix_suffix_case_and_original() {
    let mut fake = fake();
    fake.change(json!({ "method": "pattern", "prefix": "pre-", "suffix": "-suf", "random_length": 4, "random_chars": "digits" }));
    let name = sent(&mut fake, ROOM, "Holiday.Final.PNG");
    assert!(name.starts_with("pre-") && name.ends_with("-suf.PNG") && name.len() == "pre-1234-suf.PNG".len(), "{name}");
    fake.change(json!({ "pattern": "{original}_{date}_{prefix}{random}", "date_format_pattern": "YYYYMMDD", "case": "lower" }));
    let mixed = sent(&mut fake, ROOM, "Holiday.Final.PNG");
    assert!(mixed.starts_with("holiday.final_20260101_pre-") && mixed.ends_with(".PNG"), "{mixed}");
    fake.change(json!({ "pattern": "{timestamp}", "case": "keep", "extension_case": "lower" }));
    let stamp = sent(&mut fake, ROOM, "a.PNG");
    assert!(stamp.ends_with(".png") && stamp.len() == 17, "{stamp}");
    fake.change(json!({ "pattern": "{nothing}/x" }));
    assert_eq!(sent(&mut fake, ROOM, "a.png"), "{nothing}_x.png", "unknown placeholders stay, a slash can't");
    fake.assert_clean();
}

#[test]
fn prefix_suffix_and_the_original_work_in_the_other_methods_too() {
    let mut fake = fake();
    fake.change(json!({ "method": "consistent", "consistent_name": "img", "prefix": "a_", "suffix": "_z", "keep_original": true }));
    assert_eq!(sent(&mut fake, ROOM, "cat.gif"), "a_img_z_cat.gif");
    fake.assert_clean();
}

#[test]
fn only_or_except_some_extensions() {
    let mut fake = fake();
    fake.change(json!({ "method": "consistent", "extension_mode": "only", "extensions": ".PNG, jpg" }));
    assert_eq!(sent(&mut fake, ROOM, "a.png"), "image.png");
    assert_eq!(fake.upload(ROOM, "a.mp4", 1, 1), json!("unchanged"));
    assert_eq!(fake.upload(ROOM, "README", 1, 2), json!("unchanged"));
    fake.change(json!({ "extension_mode": "except" }));
    assert_eq!(fake.upload(ROOM, "a.jpg", 1, 3), json!("unchanged"));
    assert_eq!(sent(&mut fake, ROOM, "a.mp4"), "image.mp4");
    fake.assert_clean();
}

#[test]
fn spoilers_prefix_the_name_even_when_it_stays() {
    let mut fake = fake();
    fake.change(json!({ "method": "consistent", "spoiler": true }));
    assert_eq!(sent(&mut fake, ROOM, "a.png"), "SPOILER_image.png");
    assert_eq!(sent(&mut fake, ROOM, "SPOILER_old.png"), "SPOILER_image.png");
    fake.change(json!({ "anonymise": false }));
    assert_eq!(sent(&mut fake, ROOM, "a.png"), "SPOILER_a.png", "as Equicord's, with anonymising off");
    assert_eq!(fake.upload(ROOM, "SPOILER_a.png", 1, 5), json!("unchanged"), "not twice");
    fake.change(json!({ "spoiler": false }));
    assert_eq!(fake.upload(ROOM, "a.png", 1, 6), json!("unchanged"));
    fake.assert_clean();
}

#[test]
fn the_page_picks_servers_and_channels_and_both_modes() {
    let mut fake = fake();
    fake.change(json!({ "method": "consistent" }));
    fake.finish("servers.list", ok(json!([{ "id": "10", "name": "Fox Den", "muted": false }, { "id": "20", "name": "Memes", "muted": false }])));
    let page = fake.slots["settings.page"].to_string();
    for needle in ["settings_form", "\"Anonymising\"", "\"The new name\"", "\"Which files\"", "\"Spoilers\"", "\"The button and the menu\"", "Try it", "#general · Fox Den", "Ann", "None yet, so file names are anonymised everywhere."] {
        assert!(page.contains(needle), "{needle}: {page}");
    }
    // Except these: a listed server keeps its names.
    fake.set_widget("settings.page", "scope.pick.servers", "Fox Den", "");
    fake.click("settings.page", "scope.add.servers", "");
    assert_eq!(fake.storage["scope"]["servers"][0]["id"], "10");
    assert_eq!(fake.upload(ROOM, "a.png", 1, 1), json!("unchanged"));
    assert_eq!(sent(&mut fake, OTHER, "a.png"), "image.png");
    assert_eq!(sent(&mut fake, DM, "a.png"), "image.png");
    fake.set_widget("settings.page", "scope.pick.channels", "Ann", "");
    fake.click("settings.page", "scope.add.channels", "");
    assert_eq!(fake.upload(DM, "a.png", 1, 2), json!("unchanged"));
    // Only in these: the opposite.
    fake.set_widget("settings.page", "scope.mode", "Only in these", "");
    assert_eq!(sent(&mut fake, ROOM, "a.png"), "image.png");
    assert_eq!(sent(&mut fake, DM, "a.png"), "image.png");
    assert_eq!(fake.upload(OTHER, "a.png", 1, 3), json!("unchanged"));
    // A channel's own entry, too.
    fake.set_widget("settings.page", "scope.pick.channels", "#memes · Memes", "");
    fake.click("settings.page", "scope.add.channels", "");
    assert_eq!(sent(&mut fake, OTHER, "a.png"), "image.png");
    // Clear the list.
    fake.click("settings.page", "reset", "");
    assert_eq!(fake.storage["scope"]["servers"], json!([]));
    assert_eq!(fake.upload(ROOM, "a.png", 1, 4), json!("unchanged"), "an only-list with nothing on it works nowhere");
    fake.set_widget("settings.page", "scope.mode", "Everywhere except these", "");
    assert_eq!(sent(&mut fake, ROOM, "a.png"), "image.png");
    fake.assert_clean();
}

#[test]
fn the_preview_follows_the_settings_and_rolls_again() {
    let mut fake = fake();
    fake.change(json!({ "method": "consistent", "consistent_name": "same" }));
    let page = words(&fake.slots["settings.page"]);
    assert!(page.contains("holiday photo.JPG becomes same.JPG"), "{page}");
    fake.change(json!({ "method": "random", "random_length": 9 }));
    let first = words(&fake.slots["settings.page"]);
    fake.click("settings.page", "roll", "");
    let second = words(&fake.slots["settings.page"]);
    assert!(first.contains(".JPG") && second.contains(".JPG") && first != second, "{first} / {second}");
    fake.assert_clean();
}

#[test]
fn the_button_menu_keybinds_and_commands() {
    let mut fake = fake();
    open(&mut fake, ROOM, "general");
    let drawn = button(&fake);
    assert!(drawn.contains(r#""icon":"shield""#) && !drawn.contains("danger") && drawn.contains("anonymised (random characters)"), "{drawn}");
    fake.click("composer", "toggle", ROOM);
    assert_eq!(last_set(&fake, "anonymise"), json!(false));
    assert!(button(&fake).contains("danger") && button(&fake).contains(r#""selected":true"#) && button(&fake).contains("anonymising is off"), "{}", button(&fake));
    assert!(fake.toasts.last().is_some_and(|t| t.contains("stay as they are")), "{:?}", fake.toasts);
    assert_eq!(fake.upload(ROOM, "a.png", 1, 1), json!("unchanged"));
    fake.menu("toggle", ROOM);
    assert_eq!(last_set(&fake, "anonymise"), json!(true));
    fake.input(json!({ "kind": "keybind", "action": "toggle" }));
    assert_eq!(last_set(&fake, "anonymise"), json!(false));
    fake.input(json!({ "kind": "keybind", "action": "toggle_spoiler" }));
    assert_eq!(last_set(&fake, "spoiler"), json!(true));
    fake.menu("toggle_spoiler", ROOM);
    assert_eq!(last_set(&fake, "spoiler"), json!(false));
    let said = fake.toasts.len();
    fake.change(json!({ "toast": false }));
    fake.input(json!({ "kind": "keybind", "action": "toggle" }));
    assert_eq!(fake.toasts.len(), said, "toast off: silent");
    let menus = fake.manifest["menus"].to_string();
    assert!(menus.contains("composer_menu") && menus.contains("toggle_spoiler"), "{menus}");
    let off = fake.command_in("anonymise-file-names", json!({ "value": false }), ROOM);
    assert!(off.to_string().contains("disabled"), "{off}");
    assert_eq!(last_set(&fake, "anonymise"), json!(false));
    let toggled = fake.command_in("anonymise-file-names", json!({}), ROOM);
    assert!(toggled.to_string().contains("enabled"), "{toggled}");
    let spoiler = fake.command_in("spoiler", json!({}), ROOM);
    assert!(spoiler.to_string().contains("Spoiler enabled!"), "{spoiler}");
    let spoiler = fake.command_in("spoiler", json!({ "value": false }), ROOM);
    assert!(spoiler.to_string().contains("Spoiler disabled!"), "{spoiler}");
    // The tooltip says a place the list leaves out.
    fake.change(json!({ "anonymise": true }));
    fake.finish("servers.list", ok(json!([{ "id": "10", "name": "Fox Den", "muted": false }])));
    fake.set_widget("settings.page", "scope.pick.servers", "Fox Den", "");
    fake.click("settings.page", "scope.add.servers", "");
    assert!(button(&fake).contains("not in this place"), "{}", button(&fake));
    fake.change(json!({ "show_button": false }));
    assert!(!button(&fake).contains("shield"), "button gone: {}", button(&fake));
    fake.assert_clean();
}

#[test]
fn failed_calls_are_quiet_and_other_hooks_are_left_alone() {
    let mut fake = Fake::new("anonymise-file-names").answer("rooms.list", |_| json!({ "error": "no" })).answer("servers.list", |_| json!({ "error": "no" })).answer("app.locale", |_| json!({ "error": "no" })).start();
    open(&mut fake, ROOM, "general");
    fake.click("settings.page", "scope.add.channels", "");
    assert!(!words(&fake.slots["settings.page"]).is_empty());
    assert_ne!(fake.upload(ROOM, "a.png", 1, 1), json!("unchanged"), "no zone: still renames");
    assert_eq!(fake.send(ROOM, "hi"), json!("unchanged"), "a message goes as it was");
    fake.assert_clean();
}
