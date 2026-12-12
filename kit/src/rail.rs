//! Marks on the places Yapfast lists (`ui.mark_place`, `ui.clear_places`,
//! host-apis-b): a server's tile, a folder, the DM home, one of the plugin's
//! own `rail_items` buttons, and a friend's row on the friends page.
//!
//! ```ignore
//! PlaceMark::server("discord:1").badge(MemberBadge::new("3", "accent")).tooltip("3 friends online").send();
//! PlaceMark::friend("42").badge(MemberBadge::new("", "warning").icon("crown")).order(0).send(); // order: ui.modify
//! kit::rail::clear_all();
//! ```
//!
//! Badges and a tooltip need no capability; `hidden`, `name`, `icon`,
//! `unread`, `colour` and `order` change Yapfast's own list and need
//! `ui.modify` (the whole mark is refused without it). The builder clips to
//! Yapfast's limits (3 badges, a tooltip of 200 characters on 4 lines, a name
//! of 100) so one long word never loses the mark.

use serde::Serialize;
use yapfast_pdk::json::{self, Map, Value};
use yapfast_pdk::wire::method;

use crate::request::Request;
use crate::{MemberBadge, own_colour, ui};

/// The lists a place is in, as the wire names them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Spot {
    Server,
    Folder,
    Home,
    /// One of this plugin's own `rail_items`, by its action.
    RailItem,
    Friend,
}

impl Spot {
    pub fn name(self) -> &'static str {
        match self {
            Spot::Server => "server",
            Spot::Folder => "folder",
            Spot::Home => "home",
            Spot::RailItem => "rail_item",
            Spot::Friend => "friend",
        }
    }
}

/// One plugin's mark on one place.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct PlaceMark {
    place: &'static str,
    #[serde(skip_serializing_if = "String::is_empty")]
    id: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    badges: Vec<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tooltip: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    hidden: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    icon: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    unread: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    colour: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    order: Option<i32>,
}

impl PlaceMark {
    pub const BADGES: usize = 3;
    pub const TOOLTIP_CHARS: usize = 200;
    pub const TOOLTIP_LINES: usize = 4;
    pub const NAME_CHARS: usize = 100;

    pub fn on(spot: Spot, id: &str) -> Self {
        PlaceMark { place: spot.name(), id: if spot == Spot::Home { String::new() } else { id.trim().to_owned() }, ..Self::default() }
    }

    /// A server's tile, by its id (`discord:<server>`, as `servers.list` names it).
    pub fn server(id: &str) -> Self {
        Self::on(Spot::Server, id)
    }

    pub fn folder(id: &str) -> Self {
        Self::on(Spot::Folder, id)
    }

    /// The DM home at the top of the rail.
    pub fn home() -> Self {
        Self::on(Spot::Home, "")
    }

    /// One of this plugin's own `rail_items`, by its action.
    pub fn rail_item(action: &str) -> Self {
        Self::on(Spot::RailItem, action)
    }

    /// A person's row on the friends page, in every tab.
    pub fn friend(person: &str) -> Self {
        Self::on(Spot::Friend, person)
    }

    /// A badge in a member badge's shape; past three are left out. On a rail
    /// tile the first one's words are the pill at its corner.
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

    /// Off the list (`ui.modify`).
    pub fn hidden(mut self, hidden: bool) -> Self {
        self.hidden = hidden;
        self
    }

    /// In place of its name (`ui.modify`): a tile's tooltip and initials, a
    /// friend's shown name, a rail button's label.
    pub fn name(mut self, name: &str) -> Self {
        let name = ui::clip(name.trim(), Self::NAME_CHARS);
        self.name = (!name.is_empty()).then_some(name);
        self
    }

    /// A picture (`ui.modify`): an `https://` Discord CDN address for a server
    /// or folder, a kit icon's name ([`ui::ICONS`]) for the home or a rail
    /// button. Anything else is left out.
    pub fn icon(mut self, icon: &str) -> Self {
        let icon = icon.trim();
        if (icon.starts_with("https://") && icon.len() <= 512) || ui::is_icon(icon) {
            self.icon = Some(icon.to_owned());
        }
        self
    }

    /// Forces the unread dot on or off (`ui.modify`).
    pub fn unread(mut self, unread: bool) -> Self {
        self.unread = Some(unread);
        self
    }

    /// `#rrggbb` (`ui.modify`): a folder's own colour, a server's tint inside
    /// an open folder. A code that isn't one is left out.
    pub fn colour(mut self, colour: &str) -> Self {
        self.colour = own_colour(colour);
        self
    }

    /// Where a friend's row sorts, lowest first (`ui.modify`); rows no plugin
    /// orders keep Yapfast's order after them.
    pub fn order(mut self, order: i32) -> Self {
        self.order = Some(order);
        self
    }

    /// Whether sending it needs `ui.modify`.
    pub fn changes_the_list(&self) -> bool {
        self.hidden || self.name.is_some() || self.icon.is_some() || self.unread.is_some() || self.colour.is_some() || self.order.is_some()
    }

    /// Whether it says nothing: sending it takes the plugin's mark away.
    pub fn is_empty(&self) -> bool {
        self.badges.is_empty() && self.tooltip.is_none() && !self.changes_the_list()
    }

    pub fn request(&self) -> Request {
        Request::new(method::UI_MARK_PLACE, self)
    }

    /// Puts it on the place in place of the plugin's last; whether Yapfast took it.
    pub fn send(&self) -> bool {
        self.request().done()
    }
}

/// Takes back this plugin's mark on one place.
pub fn clear(spot: Spot, id: &str) -> Request {
    let mut payload = Map::new();
    payload.insert("place".into(), Value::from(spot.name()));
    if spot != Spot::Home {
        payload.insert("id".into(), Value::from(id));
    }
    Request::new(method::UI_CLEAR_PLACES, Value::Object(payload))
}

/// Takes back its marks on every place of one list.
pub fn clear_list(spot: Spot) -> Request {
    Request::new(method::UI_CLEAR_PLACES, json::json!({ "place": spot.name() }))
}

/// Takes back every mark it made.
pub fn clear_all() -> Request {
    Request::new(method::UI_CLEAR_PLACES, json::json!({}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use yapfast_pdk::json::json;

    #[test]
    fn a_mark_writes_the_wire_shape() {
        let mark = PlaceMark::server(" discord:1 ")
            .badge(MemberBadge::new("3", "accent"))
            .badge(MemberBadge::new("", "warning").icon("crown"))
            .badge(MemberBadge::new("c", "muted"))
            .badge(MemberBadge::new("d", "muted"))
            .badge(MemberBadge::new("", "muted"))
            .tooltip("a\nb\nc\nd\ne");
        let request = mark.request();
        assert_eq!(request.method, "ui.mark_place");
        assert_eq!(request.payload["place"], "server");
        assert_eq!(request.payload["id"], "discord:1");
        assert_eq!(request.payload["badges"].as_array().unwrap().len(), 3);
        assert_eq!(request.payload["badges"][1]["icon"], "crown");
        assert_eq!(request.payload["tooltip"], "a\nb\nc\nd");
        assert!(!mark.changes_the_list());
        assert!(request.payload.get("hidden").is_none());
    }

    #[test]
    fn list_changes_are_named_and_checked() {
        let mark = PlaceMark::folder("7").colour("not a colour").icon("nope").name("  ");
        assert!(!mark.changes_the_list(), "bad values are left out");
        let mark = PlaceMark::friend("42").order(-1).hidden(true).colour("#ABCDEF");
        assert!(mark.changes_the_list());
        assert_eq!(mark.request().payload["colour"], "#abcdef");
        assert_eq!(PlaceMark::home().icon("bell").request().payload, json!({ "place": "home", "icon": "bell" }));
        assert_eq!(PlaceMark::server("1").icon("https://cdn.discordapp.com/x.png").request().payload["icon"], "https://cdn.discordapp.com/x.png");
        assert!(PlaceMark::rail_item("open").is_empty());
    }

    #[test]
    fn clears_name_what_they_take_back() {
        assert_eq!(clear(Spot::Friend, "4").payload, json!({ "place": "friend", "id": "4" }));
        assert_eq!(clear(Spot::Home, "x").payload, json!({ "place": "home" }));
        assert_eq!(clear_list(Spot::Server).payload, json!({ "place": "server" }));
        assert_eq!(clear_all().method, "ui.clear_places");
    }
}
