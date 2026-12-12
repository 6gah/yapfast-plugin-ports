//! Marks on the channel list's rows and the people under a voice channel
//! (`ui.mark_row`, `ui.clear_rows`, `channels.decorate`), and the clicks on
//! those rows a manifest's `row_clicks` takes.
//!
//! ```ignore
//! RowMark::room("discord:1:2").badge(MemberBadge::new("NEW", "accent")).tooltip("Busy since noon")
//!     .button("peek", "eye", "Peek").send();
//! RowMark::person("discord:1:9", "42").hidden(true).send();   // someone under a voice channel
//! kit::rows::clear(Some("discord:1:2")).call();                // None: every row
//! // manifest: "row_clicks": ["ctrl", "middle"]; input: { kind: row_click, room, click }
//! if let Some(click) = kit::rows::RowClick::of(&input) { kit::beside::open(&click.room).call(); }
//! ```
//!
//! A mark replaces the plugin's last one on that row; one with nothing in it
//! takes it away. Up to 3 badges and 3 buttons, a tooltip of 200 characters
//! on 4 lines; the builder clips so one long word never refuses the mark.
//! `hidden` never hides an open room or the call this account is in. A
//! button's press arrives as a `widget` input from the `channel.rows` slot
//! (`slot`), its id as `id`, the room as `subject` and, on a person's row, the
//! person as `value`: a gesture.

use serde::Serialize;
use yapfast_pdk::input::Input;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::wire::method;

use crate::request::Request;
use crate::{MemberBadge, ui};

/// The slot a row button's press comes from.
pub const SLOT: &str = "channel.rows";

/// The clicks `row_clicks` takes, as the manifest names them.
pub const CLICKS: [&str; 5] = ["ctrl", "shift", "alt", "ctrl+shift", "middle"];

/// One row button.
#[derive(Clone, Debug, PartialEq, Serialize)]
struct Button {
    id: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    icon: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    label: String,
}

/// What a plugin marks one row with.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct RowMark {
    room: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    person: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    badges: Vec<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tooltip: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    hidden: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    buttons: Vec<Button>,
    #[serde(skip_serializing_if = "Option::is_none")]
    order: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    line: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    colour: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    muted: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    section: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    section_colour: Option<String>,
}

impl RowMark {
    pub const BADGES: usize = 3;
    pub const BUTTONS: usize = 3;
    pub const TOOLTIP_CHARS: usize = 200;
    pub const TOOLTIP_LINES: usize = 4;
    /// The longest name or line a row takes (the host clips at 100 and 128).
    pub const NAME_CHARS: usize = 100;
    pub const LINE_CHARS: usize = 128;
    pub const SECTION_CHARS: usize = 32;

    /// A channel's or DM's row, by its room id.
    pub fn room(room: &str) -> Self {
        RowMark { room: room.trim().to_owned(), ..Self::default() }
    }

    /// Someone's row under a voice channel.
    pub fn person(room: &str, person: &str) -> Self {
        RowMark { room: room.trim().to_owned(), person: Some(person.trim().to_owned()), ..Self::default() }
    }

    /// A badge after the name; past three are left out.
    pub fn badge(mut self, badge: MemberBadge) -> Self {
        if self.badges.len() < Self::BADGES
            && let Some(value) = badge.into_answer()
        {
            self.badges.push(value);
        }
        self
    }

    /// Hover words, clipped to 4 lines of 200 characters in all.
    pub fn tooltip(mut self, words: &str) -> Self {
        let lines: Vec<&str> = words.trim().lines().take(Self::TOOLTIP_LINES).collect();
        let words = ui::clip(&lines.join("\n"), Self::TOOLTIP_CHARS);
        self.tooltip = (!words.is_empty()).then_some(words);
        self
    }

    /// Keeps the row out of the list.
    pub fn hidden(mut self, hidden: bool) -> Self {
        self.hidden = hidden;
        self
    }

    /// An icon button shown under the pointer (`icon` from the kit's set,
    /// `label` its tooltip); an empty id or a fourth button is left out.
    pub fn button(mut self, id: &str, icon: &str, label: &str) -> Self {
        let id = id.trim();
        if !id.is_empty() && self.buttons.len() < Self::BUTTONS {
            self.buttons.push(Button { id: id.to_owned(), icon: icon.trim().to_owned(), label: ui::clip(label.trim(), 60) });
        }
        self
    }

    /// Where a DM's row sorts on the DM home, lowest first, after Discord's own
    /// pins and before the DMs no plugin orders (`ui.modify`, host-r19).
    pub fn order(mut self, order: i32) -> Self {
        self.order = Some(order);
        self
    }

    /// Shown in place of the room's name in the list, or a category's when the
    /// row is the category's id (`ui.modify`, host-r19). An empty name is left out.
    pub fn name(mut self, name: &str) -> Self {
        let name = ui::clip(name.trim(), Self::NAME_CHARS);
        self.name = (!name.is_empty()).then_some(name);
        self
    }

    /// Words under a DM's name in place of what the person is up to
    /// (`ui.modify`, host-r19); one line, clipped to 128 characters.
    pub fn line(mut self, line: &str) -> Self {
        let line = ui::clip(line.lines().next().unwrap_or_default().trim(), Self::LINE_CHARS);
        self.line = (!line.is_empty()).then_some(line);
        self
    }

    /// The colour (`#rrggbb`, or a theme tone the kit knows) the row's name,
    /// or a category's heading by the category's id, is drawn in (`ui.modify`,
    /// host-r20; an older host ignores it). An unusable colour is left out.
    pub fn colour(mut self, colour: &str) -> Self {
        self.colour = crate::look::own_colour(colour);
        self
    }

    /// Drawn as a muted channel's row, faded (host-r20).
    pub fn muted(mut self, muted: bool) -> Self {
        self.muted = muted;
        self
    }

    /// The heading a DM's row is grouped under on the DM home (`ui.modify`,
    /// host-r20); one line of up to 32 characters, an empty one left out.
    pub fn section(mut self, section: &str) -> Self {
        let section = ui::clip(section.lines().next().unwrap_or_default().trim(), Self::SECTION_CHARS);
        self.section = (!section.is_empty()).then_some(section);
        self
    }

    /// The colour (`#rrggbb`) the row's section heading is drawn in on the DM
    /// home (host-r20; the first mark naming one for a section wins, an older
    /// host ignores it). An unusable colour is left out.
    pub fn section_colour(mut self, colour: &str) -> Self {
        self.section_colour = crate::look::own_colour(colour);
        self
    }

    /// `ui.mark_row` (`channels.decorate`, answered at once).
    pub fn request(&self) -> Request {
        Request::new(method::UI_MARK_ROW, self)
    }

    /// Made now; whether Yapfast drew it.
    pub fn send(&self) -> bool {
        self.request().done()
    }
}

/// `ui.clear_rows`: what the plugin marked on one room's rows (and the people
/// under it), or on every row with `None`.
pub fn clear(room: Option<&str>) -> Request {
    match room {
        Some(room) => Request::new(method::UI_CLEAR_ROWS, json!({ "room": room })),
        None => Request::new(method::UI_CLEAR_ROWS, json!({})),
    }
}

/// A row button's press, read from a `widget` input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowPress {
    pub button: String,
    pub room: String,
    /// On a person's row, who.
    pub person: Option<String>,
}

impl RowPress {
    pub fn of(input: &Input) -> Option<Self> {
        match input {
            Input::Widget { slot, id, value, subject } if slot == SLOT => Some(RowPress {
                button: id.clone(),
                room: subject.clone(),
                person: (!value.is_empty()).then(|| value.clone()),
            }),
            _ => None,
        }
    }
}

/// A click the manifest's `row_clicks` took, in place of the room opening.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowClick {
    pub room: String,
    /// One of [`CLICKS`].
    pub click: String,
}

impl RowClick {
    pub fn of(input: &Input) -> Option<Self> {
        match input {
            Input::RowClick { room, click } => Some(RowClick { room: room.clone(), click: click.clone() }),
            _ => None,
        }
    }

    pub fn is(&self, click: &str) -> bool {
        self.click == click
    }
}

/// Whether a word is a click `row_clicks` takes.
pub fn is_click(word: &str) -> bool {
    CLICKS.contains(&word)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_clips_and_says_only_what_it_has() {
        let mark = RowMark::room(" discord:1:2 ")
            .badge(MemberBadge::new("NEW", "accent"))
            .tooltip("a\nb\nc\nd\ne")
            .button("peek", "eye", "Peek")
            .button("", "x", "none");
        let request = mark.request();
        assert_eq!(request.method, "ui.mark_row");
        assert_eq!(request.payload["room"], "discord:1:2");
        assert_eq!(request.payload["tooltip"], "a\nb\nc\nd");
        assert_eq!(request.payload["buttons"], json!([{ "id": "peek", "icon": "eye", "label": "Peek" }]));
        assert_eq!(request.payload["badges"][0]["text"], "NEW");
        assert!(request.payload.get("hidden").is_none() && request.payload.get("person").is_none());
        assert_eq!(RowMark::room("r").request().payload, json!({ "room": "r" }));
    }

    #[test]
    fn a_mark_can_order_rename_and_say_a_line() {
        let long = "x".repeat(300);
        let request = RowMark::room("discord:@me:5").order(-2).name("  Ann (pinned) ").line(&format!("Ann: hi\nsecond {long}")).request();
        assert_eq!(request.payload["order"], -2);
        assert_eq!(request.payload["name"], "Ann (pinned)");
        assert_eq!(request.payload["line"], "Ann: hi");
        assert!(RowMark::room("r").name("   ").line("").request().payload.get("name").is_none());
        let clipped = RowMark::room("r").line(&long).request();
        assert!(clipped.payload["line"].as_str().is_some_and(|line| line.chars().count() <= RowMark::LINE_CHARS));
    }

    #[test]
    fn counts_are_capped() {
        let mut mark = RowMark::person("r", "42").hidden(true);
        for n in 0..5 {
            mark = mark.badge(MemberBadge::new("x", "accent")).button(&format!("b{n}"), "", "");
        }
        let payload = mark.request().payload;
        assert_eq!(payload["badges"].as_array().unwrap().len(), 3);
        assert_eq!(payload["buttons"].as_array().unwrap().len(), 3);
        assert_eq!(payload["person"], "42");
        assert_eq!(payload["hidden"], true);
    }

    #[test]
    fn clearing() {
        assert_eq!(clear(None).payload, json!({}));
        assert_eq!(clear(Some("r")).payload, json!({ "room": "r" }));
        assert_eq!(clear(None).method, "ui.clear_rows");
    }

    #[test]
    fn presses_and_clicks_are_read_from_inputs() {
        let press = Input::Widget { slot: SLOT.into(), id: "peek".into(), value: "42".into(), subject: "discord:1:2".into() };
        assert_eq!(
            RowPress::of(&press),
            Some(RowPress { button: "peek".into(), room: "discord:1:2".into(), person: Some("42".into()) })
        );
        let other = Input::Widget { slot: "sidebar".into(), id: "x".into(), value: String::new(), subject: String::new() };
        assert_eq!(RowPress::of(&other), None);
        let click = Input::RowClick { room: "discord:1:2".into(), click: "ctrl".into() };
        let click = RowClick::of(&click).unwrap();
        assert!(click.is("ctrl") && is_click("ctrl+shift") && !is_click("double"));
        assert_eq!(RowClick::of(&other), None);
    }
}
