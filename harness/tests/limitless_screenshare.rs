//! Limitless Screenshare in the helper: a button opens the quality dialog, Go live sends the picked
//! resolution and frame rate, the settings change what is offered, and a failed call is quiet.
use ports_harness::{Fake, denied, ok, pending, words};
use serde_json::{Value, json};

fn live(fake: &Fake) -> Vec<Value> {
    fake.called_with("voice.go_live")
}

fn opened(fake: &mut Fake) {
    fake.click("voice.panel", "open", "");
}

#[test]
fn starts_with_a_button_and_no_calls() {
    let fake = Fake::new("limitless-screenshare").start();
    assert!(words(&fake.slots["voice.panel"]).contains("Stream quality"));
    assert!(!fake.slots.contains_key("dialog") && live(&fake).is_empty());
    fake.assert_clean();
}

#[test]
fn the_dialog_offers_presets_and_go_live_sends_the_pick() {
    let mut fake = Fake::new("limitless-screenshare").answer("voice.go_live", |_| ok(json!(true))).start();
    opened(&mut fake);
    let dialog = words(&fake.slots["dialog"]) + &fake.slots["dialog"].to_string();
    for want in ["Resolution", "Frame rate", "15 fps", "30 fps", "60 fps", "Go live"] {
        assert!(dialog.contains(want), "{want}: {dialog}");
    }
    fake.click("dialog", "golive", "");
    assert_eq!(live(&fake).last().unwrap(), &json!({ "resolution": "1080", "fps": 60 }));
    assert!(!fake.slots.contains_key("dialog"));
    opened(&mut fake);
    fake.set_widget("dialog", "preset", "30 fps", "");
    fake.set_widget("dialog", "resolution", "1440p", "");
    fake.click("dialog", "golive", "");
    assert_eq!(live(&fake).last().unwrap(), &json!({ "resolution": "1440", "fps": 30 }));
    // It is remembered for the next time.
    opened(&mut fake);
    fake.click("dialog", "golive", "");
    assert_eq!(live(&fake).last().unwrap(), &json!({ "resolution": "1440", "fps": 30 }));
    fake.assert_clean();
}

#[test]
fn a_typed_rate_is_clamped_to_the_max_and_half_typed_waits() {
    let mut fake = Fake::new("limitless-screenshare").setting("max_fps", json!(90)).setting("remember", json!(false)).start();
    opened(&mut fake);
    fake.set_widget("dialog", "fps", "144", "");
    fake.click("dialog", "golive", "");
    assert_eq!(live(&fake).last().unwrap()["fps"], 90);
    opened(&mut fake);
    fake.set_widget("dialog", "fps", "45", "");
    fake.set_widget("dialog", "fps", "", "");
    fake.click("dialog", "golive", "");
    assert_eq!(live(&fake).last().unwrap()["fps"], 45);
    fake.assert_clean();
}

/// The number the dialog's frame rate field is drawn with.
fn drawn_fps(fake: &Fake) -> String {
    fn find(value: &Value) -> Option<String> {
        match value {
            Value::Object(map) if map.get("kind").and_then(Value::as_str) == Some("number") => {
                map.get("value").and_then(Value::as_str).map(str::to_owned)
            }
            Value::Object(map) => map.values().find_map(find),
            Value::Array(items) => items.iter().find_map(find),
            _ => None,
        }
    }
    find(&fake.slots["dialog"]).expect("a number field in the dialog")
}

#[test]
fn the_frame_rate_field_is_drawn_with_the_rate_the_plugin_holds() {
    let mut fake = Fake::new("limitless-screenshare").setting("remember", json!(false)).start();
    opened(&mut fake);
    assert_eq!(drawn_fps(&fake), "60");
    // A rate typed or stepped to is drawn at once, so a preset of the rate the
    // field was drawn with ("60 fps" again) moves the field back too.
    fake.set_widget("dialog", "fps", "90", "");
    assert_eq!(drawn_fps(&fake), "90");
    fake.set_widget("dialog", "fps", "144", "");
    assert_eq!(drawn_fps(&fake), "120", "past the max it is drawn at the max");
    fake.set_widget("dialog", "fps", "", "");
    assert_eq!(drawn_fps(&fake), "120", "half typed waits");
    fake.set_widget("dialog", "fps", "45", "");
    assert_eq!(drawn_fps(&fake), "45");
    fake.set_widget("dialog", "preset", "60 fps", "");
    assert_eq!(drawn_fps(&fake), "60");
    fake.click("dialog", "golive", "");
    fake.assert_clean();
}

#[test]
fn the_settings_change_the_presets_the_resolutions_and_the_button() {
    let mut fake = Fake::new("limitless-screenshare")
        .setting("fps_presets", json!("24, 144"))
        .setting("show_480", json!(false))
        .setting("show_source", json!(false))
        .setting("default_resolution", json!("720"))
        .setting("default_fps", json!(30))
        .setting("button", json!("call"))
        .start();
    assert!(fake.slots.contains_key("call.actions") && !fake.slots.contains_key("voice.panel"));
    fake.click("call.actions", "open", "");
    let dialog = words(&fake.slots["dialog"]) + &fake.slots["dialog"].to_string();
    assert!(dialog.contains("24 fps") && !dialog.contains("144 fps") && !dialog.contains("60 fps"), "{dialog}");
    let raw = fake.slots["dialog"].to_string();
    assert!(dialog.contains("720p") && raw.contains(r#""options":["720p","1080p","1440p"]"#), "{raw}");
    fake.click("dialog", "golive", "");
    assert_eq!(live(&fake).last().unwrap(), &json!({ "resolution": "720", "fps": 30 }));
    let off = Fake::new("limitless-screenshare").setting("button", json!("off")).start();
    assert!(!off.slots.contains_key("voice.panel") && !off.slots.contains_key("call.actions"));
    off.assert_clean();
    fake.assert_clean();
}

#[test]
fn failures_are_a_toast_and_the_dialog_stays() {
    let mut fake = Fake::new("limitless-screenshare").answer("voice.go_live", |_| denied("not in a call")).start();
    opened(&mut fake);
    fake.click("dialog", "golive", "");
    assert!(fake.slots.contains_key("dialog"), "the dialog stays when the share didn't start");
    assert!(fake.called_with("voice.stop_live").is_empty());
    fake.assert_clean();
}

#[test]
fn go_live_during_a_share_stops_it_first() {
    let mut fake = Fake::new("limitless-screenshare")
        .answer("voice.state", |_| ok(json!({ "streaming": true, "people": [] })))
        .answer("voice.go_live", |_| ok(json!(true)))
        .answer("voice.stop_live", |_| ok(json!(true)))
        .start();
    opened(&mut fake);
    assert!(words(&fake.slots["dialog"]).contains("Restart live"));
    fake.click("dialog", "golive", "");
    assert_eq!(fake.called_with("voice.stop_live").len(), 1);
    assert_eq!(live(&fake).len(), 1);
    assert!(!fake.slots.contains_key("dialog"));
    fake.assert_clean();
}

/// test12 on Windows: Go live faulted the plugin ("yf_input: timeout") when Yapfast answered the
/// share late, as it does the first time, when it asks the person. A late answer is finished when
/// it comes: the dialog closes then, the pick is remembered, and a second click meanwhile sends
/// nothing more.
#[test]
fn a_go_live_answered_later_closes_the_dialog_when_it_comes() {
    let mut fake = Fake::new("limitless-screenshare").answer("voice.go_live", |_| pending("share")).start();
    opened(&mut fake);
    fake.set_widget("dialog", "preset", "30 fps", "");
    fake.click("dialog", "golive", "");
    assert_eq!(fake.waiting("voice.go_live"), vec![json!({ "resolution": "1080", "fps": 30 })]);
    assert!(fake.slots.contains_key("dialog"), "the dialog waits for the answer");
    fake.click("dialog", "golive", "");
    assert_eq!(live(&fake).len(), 1, "a second click while the first is on its way sends nothing");
    fake.finish("voice.go_live", ok(json!(true)));
    assert!(!fake.slots.contains_key("dialog"), "the share started: the dialog closes");
    assert!(fake.toasts.is_empty(), "{:?}", fake.toasts);
    opened(&mut fake);
    assert!(words(&fake.slots["dialog"]).contains("Go live"));
    fake.click("dialog", "golive", "");
    assert_eq!(live(&fake).last().unwrap(), &json!({ "resolution": "1080", "fps": 30 }), "the pick was remembered");
    fake.assert_clean();
}

#[test]
fn a_refusal_that_comes_later_is_a_toast_and_the_dialog_stays() {
    let mut fake = Fake::new("limitless-screenshare").answer("voice.go_live", |_| pending("share")).start();
    opened(&mut fake);
    fake.click("dialog", "golive", "");
    fake.finish("voice.go_live", denied("you said no"));
    assert!(fake.slots.contains_key("dialog"));
    assert!(fake.toasts.iter().any(|toast| toast.contains("Couldn't go live: you said no")), "{:?}", fake.toasts);
    fake.click("dialog", "golive", "");
    assert_eq!(live(&fake).len(), 2, "after the answer a click goes live again");
    fake.assert_clean();
}

#[test]
fn a_restart_whose_stop_is_answered_later_goes_live_once_it_is() {
    let mut fake = Fake::new("limitless-screenshare")
        .answer("voice.state", |_| ok(json!({ "streaming": true, "people": [] })))
        .answer("voice.stop_live", |_| pending("stop"))
        .answer("voice.go_live", |_| ok(json!(true)))
        .start();
    opened(&mut fake);
    fake.click("dialog", "golive", "");
    assert_eq!(fake.waiting("voice.stop_live").len(), 1);
    assert!(live(&fake).is_empty(), "the new share waits for the old one to stop");
    fake.finish("voice.stop_live", ok(json!(true)));
    assert_eq!(live(&fake).len(), 1);
    assert!(!fake.slots.contains_key("dialog"));
    fake.assert_clean();
}
