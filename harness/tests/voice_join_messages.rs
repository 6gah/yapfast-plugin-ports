//! Voice Join Messages in the helper: each look at the sidebar's voice
//! channels is compared with the last, and a friend joining says so in a
//! toast that opens the channel; the page's pickers fill its lists.
use std::cell::RefCell;
use std::rc::Rc;

use ports_harness::{Fake, ok, words};
use serde_json::{Value, json};

fn lounge(people: &[(&str, &str, bool)]) -> Value {
    json!({ "id": "discord:1:9", "name": "Lounge", "network": "discord", "server": "1", "dm": false,
            "voice": people.iter().map(|(id, name, own)| json!({ "id": id, "name": name, "own": own, "muted": false,
                "deafened": false, "speaking": false, "streaming": false, "video": false })).collect::<Vec<_>>() })
}

fn fake_with(rooms: Rc<RefCell<Value>>) -> ports_harness::Builder {
    let seen = rooms.clone();
    Fake::new("voice-join-messages")
        .answer("rooms.list", move |_| ok(seen.borrow().clone()))
        .answer("people.friends", |_| ok(json!([{ "id": "11", "name": "Ada", "username": "ada", "avatar": "" },
                                                  { "id": "13", "name": "Cy", "username": "cy", "avatar": "" }])))
        .answer("people.blocked", |_| ok(json!([])))
        .answer("servers.list", |_| ok(json!([{ "id": "1", "name": "Book Club", "muted": false, "muted_channels": [] }])))
}

#[test]
fn a_friend_joining_is_told() {
    let rooms = Rc::new(RefCell::new(json!([lounge(&[("12", "Bo", false)])])));
    let mut fake = fake_with(rooms.clone()).setting("leave", json!(true)).start();
    assert!(fake.toasts.is_empty(), "who is in voice already isn't news");
    assert_eq!(fake.last("timers.every")["interval_ms"], 5000);

    *rooms.borrow_mut() = json!([lounge(&[("12", "Bo", false), ("11", "Ada", false), ("14", "Stranger", false)])]);
    fake.tick("look");
    assert_eq!(fake.toasts, vec!["Ada joined Lounge with Bo and Stranger"], "only the friend");
    let toast = fake.last("ui.toast");
    assert_eq!(toast["room"], "discord:1:9", "a click opens the channel");

    *rooms.borrow_mut() = json!([lounge(&[("12", "Bo", false), ("10", "Me", true)])]);
    fake.tick("look");
    assert_eq!(fake.toasts.len(), 1, "Ada left the channel you're in, which you see yourself");

    *rooms.borrow_mut() = json!([lounge(&[("12", "Bo", false)])]);
    fake.tick("look");
    *rooms.borrow_mut() = json!([lounge(&[("12", "Bo", false), ("13", "Cy", false)])]);
    fake.tick("look");
    assert_eq!(fake.toasts.last().unwrap(), "Cy joined Lounge with Bo");
    fake.assert_clean();
}

#[test]
fn lists_and_places_filter() {
    let rooms = Rc::new(RefCell::new(json!([])));
    let mut fake = fake_with(rooms.clone())
        .setting("who", json!("everyone"))
        .setting("members", json!(false))
        .setting("notify", json!(true))
        .setting("sound", json!(true))
        .start();
    fake.click("settings.page", "#opened", "");
    let page = words(&fake.slots["settings.page"]);
    assert!(page.contains("Allowed friends") && page.contains("Book Club"), "{page}");
    for caption in ["Whose joins and where", "Messages", "How you're told"] {
        assert!(page.contains(caption), "{caption}: {page}");
    }
    fake.set_widget("settings.page", "pick.never", "Cy", "");
    fake.click("settings.page", "add.never", "");
    assert_eq!(fake.storage["never"], json!([{ "id": "13", "name": "Cy" }]));

    *rooms.borrow_mut() = json!([lounge(&[("13", "Cy", false), ("14", "Stranger", false)])]);
    fake.tick("look");
    assert_eq!(fake.toasts, vec!["Stranger joined Lounge"], "everyone, except who is never told");
    assert_eq!(fake.last("notify.send")["room"], "discord:1:9");
    assert_eq!(fake.last("audio.play")["asset"], "join");
    // Its page with a friend left out, and the toast, for the screenshots.
    fake.keep_drawings("voice-join-messages");

    fake.set_widget("settings.page", "pick.servers", "Book Club", "");
    fake.click("settings.page", "add.servers", "");
    *rooms.borrow_mut() = json!([lounge(&[("13", "Cy", false), ("14", "Stranger", false), ("15", "Dee", false)])]);
    fake.tick("look");
    assert_eq!(fake.toasts.len(), 1, "a server left out says nothing");
    fake.click("settings.page", "remove.servers.0", "");
    assert_eq!(fake.storage["servers"], json!([]));
    fake.assert_clean();
}
