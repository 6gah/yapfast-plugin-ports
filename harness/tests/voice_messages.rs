//! Voice Messages in the helper: the button records, a second click stops,
//! the recording is confirmed and sent as a voice message.
use ports_harness::{Fake, ok, words};
use serde_json::json;

#[test]
fn record_confirm_and_send() {
    let mut fake = Fake::new("voice-messages").start();
    assert!(fake.slots.contains_key("composer"));
    fake.click("composer", "record", "discord:1:2");
    assert_eq!(fake.waiting("microphone.start"), vec![json!({ "format": "opus", "max_seconds": 120 })]);
    assert!(fake.slots["composer"].to_string().contains("Stop recording"));
    fake.click("composer", "record", "discord:1:2");
    assert_eq!(fake.called_with("microphone.stop").len(), 1);
    fake.finish("microphone.start", ok(json!({ "recording": 4, "format": "opus", "duration_ms": 7200, "bytes": 30000, "waveform": "AAA=", "stopped_by": "plugin" })));
    assert!(words(&fake.slots["dialog"]).contains("0:08"));
    fake.keep_drawings("voice-messages");
    fake.click("dialog", "send", "discord:1:2");
    assert_eq!(fake.waiting("messages.voice"), vec![json!({ "room": "discord:1:2", "recording": 4 })]);
    fake.finish("messages.voice", ok(json!(true)));
    assert_eq!(fake.toasts.last().unwrap(), "Voice message sent");
    fake.assert_clean();
}

#[test]
fn straight_away_when_asked() {
    let mut fake = Fake::new("voice-messages").setting("confirm", json!(false)).start();
    fake.click("composer", "record", "discord:1:2");
    fake.finish("microphone.start", ok(json!({ "recording": 9, "duration_ms": 3000, "stopped_by": "length" })));
    assert_eq!(fake.waiting("messages.voice").len(), 1);
}
