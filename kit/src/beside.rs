//! The panel beside the conversation (split view): `ui.open_beside`,
//! `ui.close_beside`, `ui.swap_beside`, the `beside_change` event
//! (`servers.read`) and the `aside` slot.
//!
//! ```ignore
//! kit::beside::open("discord:1:2").call();          // a click (menu row, widget, row click, keybind)
//! kit::beside::swap().call();                         // a click; the two rooms trade places
//! kit::beside::close().call();                        // no gesture needed; false when nothing showed
//! if let Some(change) = kit::beside::BesideChange::read(event.payload()) { /* change.room, .split */ }
//! ```
//!
//! `open` and `swap` need a recent user gesture (or `startup.open` once in
//! the first minute after start, for `open`); they are refused for the open
//! room, a voice channel, a forum, a locked channel or a message request, and
//! with nothing open. The split view stays while other rooms show and goes
//! when its room opens in the conversation. `aside` is also a slot: draw
//! widgets in it with `ui::set_slot` (one tree, 256 elements); closing it
//! sends `dismissed`.

use serde::Deserialize;
use yapfast_pdk::json::{self, Value, json};
use yapfast_pdk::wire::method;

use crate::request::Request;

/// The side panel's slot name.
pub const ASIDE: &str = "aside";

/// The slot of icon buttons in the head of a room in split view, before its
/// More: at most 3, pressed as `widget` with the room as the subject.
pub const HEADER: &str = "aside.header";

/// `ui.focus_beside`: typing goes `beside`, to `main`, or to the `other`
/// side. A click or keybind first; refused while no split shows.
pub fn focus(to: &str) -> Request {
    Request::new(method::UI_FOCUS_BESIDE, json!({ "to": to }))
}

/// `ui.mark_beside`: a dot by the split's name, or none (`channels.decorate`).
pub fn mark(dot: bool) -> Request {
    Request::new(method::UI_MARK_BESIDE, json!({ "dot": dot }))
}

/// The `beside_focus` event: typing moved into the split's composer or out
/// of it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct BesideFocus {
    #[serde(default)]
    pub beside: bool,
    #[serde(default)]
    pub room: Option<String>,
}

impl BesideFocus {
    pub fn read(payload: &Value) -> Option<Self> {
        json::from_value(payload.clone()).ok()
    }
}

/// A row dragged onto the conversation's right half (`row_drop`, from the
/// manifest's `row_drags: ["beside"]`): the room, a gesture.
pub fn row_drop(input: &yapfast_pdk::prelude::Input) -> Option<&str> {
    match input {
        yapfast_pdk::prelude::Input::RowDrop { room, zone } if zone == "beside" => Some(room),
        _ => None,
    }
}

/// `ui.open_beside`.
pub fn open(room: &str) -> Request {
    Request::new(method::UI_OPEN_BESIDE, json!({ "room": room.trim() }))
}

/// `ui.close_beside`: `true`, or `false` when nothing showed.
pub fn close() -> Request {
    Request::new(method::UI_CLOSE_BESIDE, json!({}))
}

/// `ui.swap_beside`.
pub fn swap() -> Request {
    Request::new(method::UI_SWAP_BESIDE, json!({}))
}

/// The `beside_change` event.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct BesideChange {
    /// What shows beside now; none when it closed.
    #[serde(default)]
    pub room: Option<String>,
    /// A plugin's `open_beside` put it there, not a thread.
    #[serde(default)]
    pub split: bool,
    /// The conversation it is beside.
    #[serde(default)]
    pub open: Option<String>,
}

impl BesideChange {
    pub fn read(payload: &Value) -> Option<Self> {
        json::from_value(payload.clone()).ok()
    }

    pub fn closed(&self) -> bool {
        self.room.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calls() {
        assert_eq!(open(" discord:1:2 ").payload, json!({ "room": "discord:1:2" }));
        assert_eq!(open("r").method, "ui.open_beside");
        assert_eq!(close().method, "ui.close_beside");
        assert_eq!(swap().method, "ui.swap_beside");
        assert_eq!(ASIDE, "aside");
        assert_eq!(HEADER, "aside.header");
        assert_eq!(focus("other").payload, json!({ "to": "other" }));
        assert_eq!(focus("other").method, "ui.focus_beside");
        assert_eq!(mark(true).payload, json!({ "dot": true }));
    }

    #[test]
    fn the_event() {
        let shown = BesideChange::read(&json!({ "room": "discord:1:2", "split": true, "open": "discord:1:3" })).unwrap();
        assert!(!shown.closed() && shown.split);
        assert_eq!(shown.open.as_deref(), Some("discord:1:3"));
        let closed = BesideChange::read(&json!({ "room": null, "split": false, "open": "discord:1:3" })).unwrap();
        assert!(closed.closed());
    }
}
