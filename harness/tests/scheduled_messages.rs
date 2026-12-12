//! Scheduled Messages in the helper: a scheduled message waits for its time,
//! is sent by the timer, can be listed and cancelled.
use std::cell::Cell;
use std::rc::Rc;

use ports_harness::{Fake, ok, words};
use serde_json::json;

const NOW: u64 = 1_767_225_600_000;

#[test]
fn a_message_waits_and_is_sent() {
    let clock = Rc::new(Cell::new(NOW));
    let seen = clock.clone();
    let mut fake = Fake::new("scheduled-messages").answer("app.now", move |_| ok(json!(seen.get()))).start();
    let said = fake.command_in("schedule", json!({ "when": "10m", "text": "good morning" }), "discord:1:2");
    assert!(said["notice"]["text"].as_str().unwrap().contains("in 10 min"), "{said}");
    assert_eq!(fake.last("timers.after")["tag"], "due");
    fake.tick("due");
    assert!(fake.called_with("messages.send").is_empty(), "not due yet");
    fake.command("scheduled", json!({}));
    let list = words(&fake.slots["dialog"]);
    assert!(list.contains("Scheduled Messages") && list.contains("good morning") && list.contains("Remove"), "{list}");
    fake.keep_drawings("scheduled-messages");
    clock.set(NOW + 601_000);
    fake.tick("due");
    assert_eq!(fake.last("messages.send"), json!({ "room": "discord:1:2", "body": "good morning" }));
    assert_eq!(fake.storage["queue"], json!([]));
    fake.assert_clean();
}

#[test]
fn a_message_can_be_cancelled_and_bad_times_are_refused() {
    let mut fake = Fake::new("scheduled-messages").start();
    fake.command("schedule", json!({ "when": "1h", "text": "a" }));
    fake.command("schedule", json!({ "when": "2h", "text": "b" }));
    let bad = fake.command("schedule", json!({ "when": "whenever", "text": "c" }));
    assert!(bad["failed"]["message"].as_str().unwrap().contains("couldn't read"));
    fake.command("unschedule", json!({ "number": 1 }));
    let left = fake.storage["queue"].as_array().unwrap().clone();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0]["text"], "b");
    assert!(fake.command("unschedule", json!({ "number": 9 }))["failed"].is_object());
}

#[test]
fn what_came_due_while_closed_is_dropped_past_the_grace() {
    let clock = Rc::new(Cell::new(NOW + 3_600_000));
    let seen = clock.clone();
    let queue = json!([{ "n": 1, "room": "discord:1:2", "text": "old", "at": NOW }, { "n": 2, "room": "discord:1:2", "text": "recent", "at": NOW + 3_600_000 - 60_000 }]);
    let mut fake = Fake::new("scheduled-messages")
        .stored("queue", queue)
        .answer("app.now", move |_| ok(json!(seen.get())))
        .start();
    fake.tick("due");
    assert_eq!(fake.called_with("messages.send").len(), 1);
    assert_eq!(fake.last("messages.send")["body"], "recent");
    assert!(fake.toasts.iter().any(|t| t.contains("dropped")));
}

#[test]
fn a_refused_message_is_tried_again() {
    let clock = Rc::new(Cell::new(NOW));
    let seen = clock.clone();
    let refusals = Rc::new(Cell::new(1));
    let left = refusals.clone();
    let mut fake = Fake::new("scheduled-messages")
        .answer("app.now", move |_| ok(json!(seen.get())))
        .answer("messages.send", move |_| {
            if left.get() > 0 {
                left.set(left.get() - 1);
                ports_harness::denied("wait 4 s")
            } else {
                ok(json!(true))
            }
        })
        .start();
    fake.command_in("schedule", json!({ "when": "1m", "text": "hello later" }), "discord:1:2");
    clock.set(NOW + 61_000);
    fake.tick("due");
    assert!(fake.toasts.iter().any(|t| t.contains("trying again")), "{:?}", fake.toasts);
    assert_eq!(fake.storage["queue"].as_array().unwrap().len(), 1, "kept for another try");
    clock.set(NOW + 95_000);
    fake.tick("due");
    assert_eq!(fake.called_with("messages.send").len(), 2);
    assert_eq!(fake.storage["queue"], json!([]));
    assert!(fake.toasts.iter().any(|t| t.contains("Sent a scheduled message")));
    fake.keep_drawings("scheduled-messages");
}

#[test]
fn a_conversation_sends_at_most_its_share_each_minute() {
    let clock = Rc::new(Cell::new(NOW + 1_000));
    let seen = clock.clone();
    let item = |n: u64, room: &str| json!({ "n": n, "room": room, "text": format!("m{n}"), "at": NOW });
    let mut fake = Fake::new("scheduled-messages")
        .stored("queue", json!([item(1, "discord:1:2"), item(2, "discord:1:2"), item(3, "discord:1:3")]))
        .setting("per_minute", json!(1))
        .answer("app.now", move |_| ok(json!(seen.get())))
        .start();
    for _ in 0..4 {
        fake.tick("due");
    }
    let bodies: Vec<_> = fake.called_with("messages.send").iter().map(|sent| sent["body"].clone()).collect();
    assert_eq!(bodies, vec![json!("m1"), json!("m3")], "m2 waits for the next minute");
    clock.set(NOW + 61_000);
    fake.tick("due");
    assert_eq!(fake.last("messages.send")["body"], "m2");
}

#[test]
fn the_list_dialog_removes_and_clears_and_says_when_empty() {
    let mut fake = Fake::new("scheduled-messages").start();
    fake.command("scheduled", json!({}));
    assert!(words(&fake.slots["dialog"]).contains("No scheduled messages"));
    fake.command("schedule", json!({ "when": "1h", "text": "a" }));
    fake.command("schedule", json!({ "when": "2h", "text": "b" }));
    fake.command("scheduled", json!({}));
    assert!(words(&fake.slots["dialog"]).contains("Clear all"));
    fake.click("dialog", "cancel.1", "");
    let left = fake.storage["queue"].as_array().unwrap().clone();
    assert_eq!((left.len(), left[0]["text"].clone()), (1, json!("b")));
    assert!(!words(&fake.slots["dialog"]).contains("\u{b7} in 1 hour") && words(&fake.slots["dialog"]).contains("b"));
    fake.click("dialog", "clear", "");
    assert_eq!(fake.storage["queue"], json!([]));
    assert!(words(&fake.slots["dialog"]).contains("No scheduled messages"));
}

#[test]
fn the_calendar_button_opens_a_form_that_schedules() {
    let clock = Rc::new(Cell::new(NOW));
    let seen = clock.clone();
    let mut fake = Fake::new("scheduled-messages").answer("app.now", move |_| ok(json!(seen.get()))).start();
    assert!(fake.slots["composer"].to_string().contains(r#""icon":"calendar""#));
    fake.click("composer", "schedule", "discord:1:2");
    assert!(fake.refusals.is_empty() && fake.slots.contains_key("dialog"), "refused {:?} logs {:?} faults {:?}", fake.refusals, fake.logs, fake.faults);
    assert!(words(&fake.slots["dialog"]).contains("Schedule Message"));
    // Nothing typed: no message to schedule, said in the form.
    fake.click("dialog", "schedule", "");
    assert!(words(&fake.slots["dialog"]).contains("Please type the message"), "{}", words(&fake.slots["dialog"]));
    fake.set_widget("dialog", "text", "hello later", "");
    fake.set_widget("dialog", "when", "whenever", "");
    fake.click("dialog", "schedule", "");
    assert!(words(&fake.slots["dialog"]).contains("valid delay"), "{}", words(&fake.slots["dialog"]));
    // The delay is minutes, as the original's field.
    fake.set_widget("dialog", "when", "10", "");
    fake.click("dialog", "schedule", "");
    let queue = fake.storage["queue"].as_array().unwrap().clone();
    assert_eq!((queue.len(), queue[0]["room"].clone(), queue[0]["text"].clone()), (1, json!("discord:1:2"), json!("hello later")));
    assert_eq!(queue[0]["at"], json!(NOW + 600_000));
    // Specific Time takes a clock time or a date.
    fake.click("composer", "schedule", "discord:1:2");
    fake.set_widget("dialog", "mode", "Specific Time", "");
    assert!(words(&fake.slots["dialog"]).contains("Time"));
    fake.keep_drawings("scheduled-messages-form");
    fake.assert_clean();
}
