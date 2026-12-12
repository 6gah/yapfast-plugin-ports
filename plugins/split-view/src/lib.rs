//! Split View: a channel, thread or DM beside the open one.
//!
//! Built from the behaviour of the Split view in Yapfast's own pull requests
//! #344 and #348 (owner features, not Vencord plugins). Yapfast's
//! `ui.open_beside` shows the room beside the conversation with its own
//! messages, composer and width; this plugin is what asks for it: a menu row,
//! Ctrl+click or a middle click on a sidebar row, a row dragged onto the
//! conversation's right half, a notification's Open in split view, and the
//! start-up reopening of the last split. Its head has Swap sides; Ctrl+Tab
//! moves typing between the two composers and Ctrl+W closes it while it
//! shows; a dot marks it when someone writes there while typing is elsewhere.

use kit::beside::{BesideChange, BesideFocus};
use kit::notify::Press;
use kit::rows::RowClick;
use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::hook::NotificationPending;
use yapfast_pdk::json::json;
use yapfast_pdk::prelude::*;
use yapfast_pdk::ui::NotifyButton;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// The settings page: the switch, then what hangs off it, as the pull
/// request's Settings > Messages lists them.
const SECTIONS: &[(&str, &[&str])] = &[
    ("Split view", &["split_view"]),
    ("Ways to open it", &["split_click", "split_drag", "split_notify"]),
    ("While it shows", &["split_dot"]),
    ("Next start", &["split_restore"]),
];
/// The notification button's id starts with this; the room follows.
const PRESS: &str = "split|";
/// Where the room kept for the next start lives.
const KEPT: &str = "split_room";
/// The pane head's Swap sides button.
const SWAP: &str = "swap";

#[derive(Default)]
struct Split {
    host: Host,
    /// The conversation that is open, and the one before it.
    open: String,
    before: String,
    /// What this plugin has beside the conversation now.
    split: Option<String>,
    /// Typing is in the split's composer.
    typing_here: bool,
    /// The dot by the split's name shows.
    dot: bool,
    /// The start-up reopening has been tried.
    restored: bool,
}

/// What a notification button's id says: the room to open beside.
pub fn press_room(id: &str) -> Option<&str> {
    id.strip_prefix(PRESS).filter(|room| !room.is_empty())
}

/// Whether a room can have a split at all (Discord's; Matrix rooms cannot).
pub fn splittable(room: &str) -> bool {
    room.starts_with("discord:")
}

fn open_plainly(room: &str) {
    let _ = yapfast_pdk::call::send(method::DISCORD_OPEN_ROOM, json!({ "room": room }));
}

impl Split {
    /// The conversation open now: what `rooms.selected` answered, or what an
    /// event named. The one before it is kept for a Ctrl+click on the open row.
    fn opened(&mut self, room: &str) {
        if room.is_empty() || room == self.open {
            return;
        }
        let old = std::mem::replace(&mut self.open, room.to_owned());
        if !old.is_empty() {
            self.before = old;
        }
    }

    /// Asks the host which conversation is open, when this plugin has not
    /// learned it yet (it started with one open, before any `room_selected`).
    fn learn_open(&mut self) {
        if !self.open.is_empty() {
            return;
        }
        if let Some(HostReturn::Ok(room)) = self.host.ask(method::ROOMS_SELECTED, json!({}), "selected") {
            self.opened(room["id"].as_str().unwrap_or_default());
        }
    }

    fn on(&self) -> bool {
        self.host.boolean("split_view")
    }

    fn kept(&self) -> Option<String> {
        self.host.get::<String>(KEPT).filter(|room| !room.is_empty())
    }

    fn forget(&mut self) {
        if self.kept().is_some() {
            self.host.remove(KEPT);
        }
    }

    /// The room beside the open one, with typing going there as it opens. A
    /// refusal (a voice channel, a forum, a locked channel, a message
    /// request) says so once.
    fn show(&mut self, room: &str) {
        if !self.on() || room.is_empty() {
            return;
        }
        if !splittable(room) || !kit::beside::open(room).done() {
            ui::toast("That conversation can't open in a split view");
            return;
        }
        // Typing goes to the split's composer as it opens, as the pull
        // request's does; the click that opened it allows the move.
        let _ = kit::beside::focus("beside").call();
    }

    /// A click on a row, a menu row, a drop or a notification button: the
    /// room beside; the open room goes there and the one before it opens.
    fn take(&mut self, room: &str) {
        if room == self.open {
            if self.before.is_empty() || self.before == room {
                return;
            }
            let before = self.before.clone();
            open_plainly(&before);
        }
        self.show(room);
    }

    fn row_click(&mut self, click: RowClick) {
        if self.on() && self.host.boolean("split_click") {
            self.take(&click.room);
        } else {
            // The manifest took the click; give the room back as a plain click.
            open_plainly(&click.room);
        }
    }

    /// A row let go on the conversation's right half.
    fn row_drop(&mut self, room: &str) {
        if self.on() && self.host.boolean("split_drag") {
            self.take(room);
        }
    }

    /// The reopening of the kept room, once, when a conversation is open.
    fn restore(&mut self) {
        if self.restored || self.open.is_empty() {
            return;
        }
        self.restored = true;
        if !self.on() || !self.host.boolean("split_restore") {
            self.forget();
            return;
        }
        let Some(room) = self.kept().filter(|room| *room != self.open) else {
            return;
        };
        if !kit::beside::open(&room).done() {
            self.forget();
        }
    }

    fn beside_changed(&mut self, change: BesideChange) {
        // The event names the conversation it is beside: a swap changes it
        // without a `room_selected`, and a plugin that started with one open
        // learns it here.
        if let Some(open) = change.open.as_deref() {
            self.opened(open);
        }
        let before = self.split.clone();
        self.split = change.room.clone().filter(|_| change.split);
        match &self.split {
            Some(room) if self.host.boolean("split_restore") => {
                let room = room.clone();
                self.host.put(KEPT, &room);
            }
            None if self.restored => self.forget(),
            _ => {}
        }
        if self.split != before {
            self.set_dot(false);
        }
        self.draw();
    }

    /// Typing moved into the split's composer or out of it: the dot goes
    /// as typing moves to it.
    fn focus_changed(&mut self, focus: BesideFocus) {
        self.typing_here = focus.beside;
        if focus.beside {
            self.set_dot(false);
        }
    }

    /// A message from someone else in the split while typing is on the other
    /// side puts the dot by its name; its own messages make none.
    fn message(&mut self, room: Option<&str>, own: bool) {
        let here = self.split.as_deref().is_some_and(|split| Some(split) == room);
        if here && !own && !self.typing_here && self.on() && self.host.boolean("split_dot") {
            self.set_dot(true);
        }
    }

    fn set_dot(&mut self, dot: bool) {
        if self.dot != dot {
            self.dot = dot;
            let _ = kit::beside::mark(dot).call();
        }
    }

    /// Swap sides in the split's head, while the open room can take its
    /// place (a Discord room; not on the friends list).
    fn draw(&self) {
        if self.split.is_none() || !self.on() || !splittable(&self.open) {
            ui::clear_slot(kit::beside::HEADER);
            return;
        }
        ui::set_slot(
            kit::beside::HEADER,
            ui::tree([ui::row([ui::icon_button(SWAP, "arrows-left-right", "Swap sides")])]),
        );
    }

    fn act(&mut self, action: &str) {
        if self.split.is_none() || !self.on() {
            return;
        }
        match action {
            SWAP => {
                // The two rooms change places; no `room_selected` tells of it.
                if kit::beside::swap().done()
                    && let Some(side) = self.split.take()
                {
                    let main = std::mem::replace(&mut self.open, side);
                    self.before = main.clone();
                    self.split = Some(main);
                }
                let _ = kit::beside::focus("beside").call();
                self.draw();
            }
            "other_side" => {
                let _ = kit::beside::focus("other").call();
            }
            "close" => {
                kit::beside::close().call();
            }
            _ => {}
        }
    }

    /// A message's notification that shows: Open in split view after Open,
    /// for a room the split can show (not the open one, not the split's).
    fn notification(&mut self, n: &NotificationPending) -> HookOutcome {
        let wanted = self.on()
            && self.host.boolean("split_notify")
            && n.show
            && splittable(&n.room)
            && n.room != self.open
            && self.split.as_deref() != Some(n.room.as_str());
        if !wanted {
            return HookOutcome::unchanged();
        }
        let mut shown = n.clone();
        shown.buttons = vec![NotifyButton {
            id: format!("{PRESS}{}", n.room),
            label: "Open in split view".to_owned(),
        }];
        HookOutcome::notification(shown)
    }
}

impl Plugin for Split {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        kit::form::show(None, SECTIONS);
        self.learn_open();
        self.restore();
        self.draw();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        for (tag, reply) in &answers.replies {
            if tag == "selected"
                && let HostReturn::Ok(room) = reply
            {
                self.opened(room["id"].as_str().unwrap_or_default());
                self.restore();
                self.draw();
            }
        }
        if answers.touched() {
            if !self.on() {
                if self.split.take().is_some() {
                    kit::beside::close().call();
                }
                self.set_dot(false);
                self.forget();
            } else {
                if !self.host.boolean("split_restore") {
                    self.forget();
                }
                if !self.host.boolean("split_dot") {
                    self.set_dot(false);
                }
            }
            self.draw();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        let name = match event.kind() {
            EventKind::Other(name) => name.as_str(),
            _ => "",
        };
        // Any event is a chance to learn the open room if it is still unknown.
        if !matches!(event, Event::RoomSelected(_)) {
            self.learn_open();
        }
        match &event {
            Event::RoomSelected(_) => {
                let room = event.room().unwrap_or_default().to_owned();
                if room != self.open {
                    self.before = std::mem::replace(&mut self.open, room);
                }
                self.restore();
                self.draw();
            }
            Event::MessageCreate(envelope) => {
                let own = envelope.own;
                self.message(event.room(), own);
            }
            Event::Other(_) if name == "beside_change" => {
                if let Some(change) = BesideChange::read(event.payload()) {
                    self.beside_changed(change);
                }
            }
            Event::Other(_) if name == "beside_focus" => {
                if let Some(focus) = BesideFocus::read(event.payload()) {
                    self.focus_changed(focus);
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn hook(&mut self, _ctx: &Context<'_>, hook: HookRequest) -> Result<HookOutcome> {
        match hook.notification().filter(|_| hook.hook == HookKind::NotificationPreShow) {
            Some(n) => Ok(self.notification(n)),
            None => Ok(HookOutcome::unchanged()),
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        if let Some(click) = RowClick::of(&input) {
            self.row_click(click);
            return;
        }
        if let Some(room) = kit::beside::row_drop(&input) {
            let room = room.to_owned();
            self.row_drop(&room);
            return;
        }
        if let Some(press) = Press::of(&input) {
            if let Some(room) = press_room(&press.id) {
                let room = room.to_owned();
                self.take(&room);
            }
            return;
        }
        match input {
            Input::Menu { action, target } if action == "open" => self.take(&target),
            Input::Keybind { action } => self.act(&action),
            Input::Widget { slot, id, .. } if slot == kit::beside::HEADER => self.act(&id),
            _ => {}
        }
    }
}

yapfast_plugin!(Split);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_button_id_names_its_room() {
        assert_eq!(press_room("split|discord:1:2"), Some("discord:1:2"));
        assert_eq!(press_room("split|"), None);
        assert_eq!(press_room("other"), None);
    }

    #[test]
    fn only_discord_rooms_split() {
        assert!(splittable("discord:1:2"));
        assert!(!splittable("matrix:!a:b"));
    }

    #[test]
    fn every_setting_has_a_section() {
        assert!(kit::form::missing(MANIFEST, SECTIONS).is_empty(), "{:?}", kit::form::missing(MANIFEST, SECTIONS));
    }
}
