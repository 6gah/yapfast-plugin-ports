//! Better Sessions in the helper: the device list with exact times and own
//! names, a notification for a new device, gentle looking.
use ports_harness::{Fake, ok, words};
use serde_json::json;

fn two() -> serde_json::Value {
    json!([
        { "id_hash": "aaa", "last_used": "2026-01-01T00:00:00.000000+00:00", "os": "Linux", "platform": "Firefox", "location": "Berlin, Germany" },
        { "id_hash": "bbb", "last_used": "2025-12-30T00:00:00+00:00", "os": "Android", "platform": "Discord Android", "location": "Paris, France" }
    ])
}

fn three() -> serde_json::Value {
    let mut list = two();
    list.as_array_mut().unwrap().push(json!({ "id_hash": "ccc", "last_used": "2026-01-01T00:00:00Z", "os": "Windows", "platform": "Chrome", "location": "Oslo, Norway" }));
    list
}

fn start(list: serde_json::Value) -> ports_harness::Builder {
    Fake::new("better-sessions")
        .answer("account.sessions", move |_| ok(list.clone()))
        .answer("app.locale", |_| ok(json!({ "utc_offset_minutes": 0 })))
}

#[test]
fn first_look_learns_and_a_later_new_device_notifies() {
    let fake = start(two()).setting("tell_existing", json!(false)).start();
    assert_eq!(fake.called_with("account.sessions").len(), 1, "one look at start");
    assert!(fake.called_with("notify.send").is_empty(), "the first look only learns the devices when that is asked");
    assert_eq!(fake.storage["sessions"]["aaa"]["new"], true);
    let page = words(&fake.slots["settings.page"]);
    assert!(page.contains("Linux") && page.contains("Firefox") && page.contains("Berlin") && page.contains("Android"), "{page}");
    assert_eq!(page.matches("Linux \u{b7} Firefox").count(), 1, "an unnamed device names its os and browser once: {page}");
    assert!(page.contains("NEW"), "{page}");
    assert!(page.contains("Rename") && page.contains("ago") || page.contains("Active"), "{page}");
    fake.assert_clean();
}

#[test]
fn a_new_device_is_told_with_the_words() {
    let mut fake = start(three()).stored("sessions", json!({ "aaa": { "name": "", "new": false }, "bbb": { "name": "", "new": false } })).start();
    assert_eq!(fake.called_with("notify.send").len(), 1);
    assert_eq!(fake.last("notify.send")["text"], "New session: Windows \u{b7} Chrome \u{b7} Oslo, Norway");
    assert!(fake.toasts.is_empty(), "desktop notification only by default");
    fake.change(json!({ "how": "both", "new_text": "$name signed in", "notify_new": true }));
    fake.assert_clean();
}

#[test]
fn toast_and_off_and_first_time_all() {
    let fake = start(three()).setting("how", json!("toast")).stored("sessions", json!({ "aaa": { "name": "", "new": false }, "bbb": { "name": "", "new": false } })).start();
    assert!(fake.called_with("notify.send").is_empty());
    assert!(fake.toasts.iter().any(|t| t.contains("Windows")), "{:?}", fake.toasts);
    let fake = start(three()).setting("notify_new", json!(false)).stored("sessions", json!({ "aaa": { "name": "", "new": false } })).start();
    assert!(fake.called_with("notify.send").is_empty() && fake.toasts.is_empty());
    let fake = start(three()).setting("tell_existing", json!(true)).start();
    assert_eq!(fake.called_with("notify.send").len(), 3, "all three told on the first run when asked");
    let fake = start(three()).setting("check_on_start", json!(false)).start();
    assert!(fake.called_with("account.sessions").is_empty(), "no look at start when off");
}

#[test]
fn many_new_at_once_are_one_summary() {
    let mut list = three();
    for n in 0..4 {
        list.as_array_mut().unwrap().push(json!({ "id_hash": format!("x{n}"), "os": "Linux", "platform": "Firefox" }));
    }
    let fake = start(list).setting("tell_existing", json!(true)).start();
    assert_eq!(fake.called_with("notify.send").len(), 1);
    assert!(fake.last("notify.send")["text"].as_str().unwrap().contains("7 new sessions"));
}

#[test]
fn background_check_is_a_timer_and_gentle() {
    let mut fake = start(two()).setting("background_check", json!(true)).setting("check_interval", json!(5)).start();
    let every = fake.called_with("timers.every");
    assert_eq!(every.len(), 1);
    assert_eq!(every[0]["interval_ms"], 300_000);
    assert_eq!(fake.called_with("account.sessions").len(), 1);
    fake.tick("check");
    assert_eq!(fake.called_with("account.sessions").len(), 1, "within the gap a tick asks nothing");
    fake.change(json!({ "min_gap": 5 }));
    fake.assert_clean();
    let off = start(two()).start();
    assert!(off.called_with("timers.every").is_empty(), "no timer unless asked");
}

#[test]
fn naming_a_device() {
    let mut fake = start(two()).start();
    let rename = format!("rename.{}", "aaa".bytes().map(|b| format!("{b:02x}")).collect::<String>());
    fake.click("settings.page", &rename, "");
    let dialog = words(&fake.slots["dialog"]);
    assert!(dialog.contains("Rename") && dialog.contains("New device name") && dialog.contains("Reset name"), "{dialog}");
    fake.set_widget("dialog", "name", "Work laptop", "");
    fake.click("dialog", "save", "");
    assert_eq!(fake.storage["sessions"]["aaa"]["name"], "Work laptop");
    let page = words(&fake.slots["settings.page"]);
    assert!(page.contains("Work laptop*"), "{page}");
    fake.change(json!({ "named_mark": "" }));
    fake.click("settings.page", &rename, "");
    fake.click("dialog", "reset", "");
    assert_eq!(fake.storage["sessions"]["aaa"]["name"], "");
    assert!(words(&fake.slots["settings.page"]).contains("Linux \u{b7} Firefox"));
    fake.assert_clean();
}

#[test]
fn times_new_marks_and_dialog() {
    let mut fake = start(two()).setting("time_style", json!("exact")).setting("clock", json!("12h")).start();
    fake.command("sessions", json!({}));
    let list = words(&fake.slots["dialog"]);
    assert!(list.contains("Devices") && list.contains("Dec 30, 2025, 12:00:00 AM"), "{list}");
    fake.change(json!({ "time_style": "both", "show_location": false }));
    fake.click("settings.page", "#opened", "");
    let page = words(&fake.slots["settings.page"]);
    assert!(!page.contains("Berlin") && page.contains("Request"), "{page}");
    fake.click("settings.page", "#opened", "");
    assert!(!words(&fake.slots["settings.page"]).contains("NEW"), "seen once");
    assert_eq!(fake.storage["sessions"]["aaa"]["new"], false);
    fake.keep_drawings("better-sessions");
    fake.assert_clean();
}

#[test]
fn a_failed_look_is_quiet() {
    let fake = Fake::new("better-sessions")
        .answer("account.sessions", |_| ports_harness::denied("no"))
        .answer("app.locale", |_| ok(json!({ "utc_offset_minutes": 0 })))
        .start();
    assert!(fake.called_with("notify.send").is_empty() && fake.toasts.is_empty());
    assert!(words(&fake.slots["settings.page"]).contains("Couldn't read your devices"));
    fake.assert_clean();
}

#[test]
fn clicking_the_notice_opens_the_list_and_looks_gently() {
    let mut fake = start(three()).setting("how", json!("both")).stored("sessions", json!({ "aaa": { "name": "", "new": false }, "bbb": { "name": "", "new": false } })).start();
    assert_eq!(fake.called_with("notify.send").len(), 1);
    assert!(fake.toasts.iter().any(|t| t.contains("Windows")), "{:?}", fake.toasts);
    fake.input(json!({ "kind": "clicked", "from": "notification", "id": "new-session" }));
    let list = words(&fake.slots["dialog"]);
    assert!(list.contains("Devices") && list.contains("Windows") && list.contains("NEW"), "{list}");
    assert_eq!(fake.called_with("account.sessions").len(), 1, "a look inside the gap is not asked again");
    fake.click("settings.page", "refresh", "");
    assert_eq!(fake.called_with("account.sessions").len(), 1, "Refresh waits its own gap too");
    fake.assert_clean();
}
