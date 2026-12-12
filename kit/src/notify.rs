//! OS notifications with buttons (`notify.send`, `notifications`), and what
//! comes back; and the one-time open at start (`startup.open`).
//!
//! ```ignore
//! kit::notify::Notice::new("Ann joined voice").room("discord:1:2").id("peek")
//!     .button("join", "Join").button("dismiss", "Later").request().done();
//! match kit::notify::Press::of(&input) { Some(p) if p.id == "join" => { .. } _ => {} }
//! // with `startup.open` in the manifest, within the first minute after start:
//! kit::beside::open("discord:1:2").call();   // or discord.open_room, once, no click needed
//! ```
//!
//! Up to 3 buttons of 32 characters, drawn after Open by the system's
//! notifications (Linux; Windows shows none yet). A click on the notice, or
//! on a button, reaches `yf_input` as `clicked` with `from: "notification"` and
//! the id (empty when only a room was given); it is the person's gesture, and
//! a button press opens no room. `room` must be a conversation this account
//! can see.

use serde::Serialize;
use yapfast_pdk::input::Input;
use yapfast_pdk::wire::method;

use crate::request::Request;

pub const MAX_BUTTONS: usize = 3;
pub const BUTTON_CHARS: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
struct Button {
    id: String,
    label: String,
}

/// One notification, built.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Notice {
    text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    room: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    buttons: Vec<Button>,
}

impl Notice {
    pub fn new(text: &str) -> Self {
        Notice { text: text.to_owned(), room: None, id: None, buttons: Vec::new() }
    }

    /// Clicking it opens this room.
    pub fn room(mut self, room: &str) -> Self {
        self.room = Some(room.trim().to_owned()).filter(|r| !r.is_empty());
        self
    }

    /// Clicking it tells the plugin, under this id.
    pub fn id(mut self, id: &str) -> Self {
        self.id = Some(id.trim().to_owned()).filter(|r| !r.is_empty());
        self
    }

    /// A button; a fourth, or one with no id or words, is left out.
    pub fn button(mut self, id: &str, label: &str) -> Self {
        let (id, label) = (id.trim(), crate::ui::clip(label.trim(), BUTTON_CHARS));
        if !id.is_empty() && !label.is_empty() && self.buttons.len() < MAX_BUTTONS {
            self.buttons.push(Button { id: id.to_owned(), label });
        }
        self
    }

    pub fn request(&self) -> Request {
        Request::new(method::NOTIFY_SEND, self)
    }
}

/// A click on one of the plugin's own notifications.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Press {
    /// The notice's id or the button's; empty for a click on a room-only notice.
    pub id: String,
}

impl Press {
    pub fn of(input: &Input) -> Option<Self> {
        match input {
            Input::Clicked { from, id } if from == "notification" => Some(Press { id: id.clone() }),
            _ => None,
        }
    }
}

/// A click on one of the plugin's own toasts.
pub fn toast_click(input: &Input) -> Option<&str> {
    match input {
        Input::Clicked { from, id } if from == "toast" => Some(id),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use yapfast_pdk::json::json;

    #[test]
    fn a_notice_with_buttons() {
        let request = Notice::new("hi").room(" discord:1:2 ").id("a").button("go", "Go").button("", "x").button("n", "").request();
        assert_eq!(request.method, "notify.send");
        assert_eq!(request.payload, json!({ "text": "hi", "room": "discord:1:2", "id": "a", "buttons": [{ "id": "go", "label": "Go" }] }));
        assert_eq!(Notice::new("t").request().payload, json!({ "text": "t" }));
    }

    #[test]
    fn buttons_are_capped_and_clipped() {
        let mut n = Notice::new("t");
        for i in 0..5 {
            n = n.button(&format!("b{i}"), &"w".repeat(80));
        }
        let buttons = n.request().payload["buttons"].as_array().unwrap().clone();
        assert_eq!(buttons.len(), 3);
        assert_eq!(buttons[0]["label"].as_str().unwrap().chars().count(), BUTTON_CHARS);
    }

    #[test]
    fn clicks_are_read() {
        let n = Input::Clicked { from: "notification".into(), id: "join".into() };
        assert_eq!(Press::of(&n), Some(Press { id: "join".into() }));
        let t = Input::Clicked { from: "toast".into(), id: "x".into() };
        assert_eq!(Press::of(&t), None);
        assert_eq!(toast_click(&t), Some("x"));
        assert_eq!(toast_click(&n), None);
    }
}
