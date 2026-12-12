//! Ghosted: a button at the foot of the rail for the DMs you left unanswered.
//!
//! A port of Equicord's Ghosted (GPL-3.0-or-later, vei, sadan, justjxke, iamme); none of its code
//! is used. A DM is a ghost while the last message in it is someone else's: `message_create`
//! adds it, your own message (or Unghost in its menu) takes it away. The rail button carries the
//! count (`ui.mark_place` on the plugin's own `rail_item`), its press opens the list.

use kit::rows::{self, RowMark};
use kit::{Host, MemberBadge, PlaceMark, ui};
use serde::{Deserialize, Serialize};
use yapfast_pdk::discord;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const ACTION: &str = "ghosts";
const KEY: &str = "ghosts";
const EXPIRE: &str = "expire";
/// A direct message or group chat's room id.
const DM_PREFIX: &str = "discord:@me:";
/// Storage is 1 MiB; this many ghosts is a few tens of KiB.
const MOST: usize = 200;

/// A DM whose last message is waiting for an answer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ghost {
    pub room: String,
    pub person: String,
    pub name: String,
    pub avatar: String,
    /// The message's own id, so an edit can change the question mark.
    pub message: String,
    pub at: u64,
    pub question: bool,
}

#[derive(Default)]
struct Ghosted {
    host: Host,
    ghosts: Vec<Ghost>,
    loaded: bool,
    /// What the button last said, so an unchanged state sends nothing.
    shown: Option<Value>,
    /// The DM rows badged now (`ui.mark_row`), to take back the ones no longer waiting.
    badged: Vec<String>,
}

/// "Ada", "Ada, Bo", "6 Ghosted Users": the original's tooltip.
pub fn tooltip(names: &[&str]) -> String {
    match names.len() {
        0 => "No Ghosted Users".into(),
        1..=5 => names.join(", "),
        n => format!("{n} Ghosted Users"),
    }
}

/// "5 min ago", "3 hours ago", "2 days ago".
pub fn ago(now: u64, at: u64) -> String {
    let minutes = now.saturating_sub(at) / 60_000;
    let (n, unit) = match minutes {
        0..=59 => (minutes.max(1), "min"),
        60..=1439 => (minutes / 60, "hour"),
        _ => (minutes / 1440, "day"),
    };
    let plural = if unit == "min" || n == 1 { "" } else { "s" };
    format!("{n} {unit}{plural} ago")
}

/// Whether the DM is a group chat (`rooms.get`'s `group`).
fn is_group(room: &str) -> bool {
    discord::room(room).ok().flatten().is_some_and(|view| view.group)
}

fn channel(room: &str) -> &str {
    room.rsplit(':').next().unwrap_or(room)
}

impl Ghosted {
    fn load(&mut self) {
        if !self.loaded {
            self.ghosts = self.host.get::<Vec<Ghost>>(KEY).unwrap_or_default();
            self.loaded = true;
        }
    }

    fn save(&mut self) {
        self.host.put(KEY, &self.ghosts);
    }

    fn limit(&self) -> u64 {
        self.host.string("max_inactive").parse().unwrap_or(0)
    }

    fn exempt(&self, person: &str) -> bool {
        match self.host.setting("exempt_people") {
            Some(Value::Array(list)) => list.iter().filter_map(Value::as_str).any(|one| one == person),
            Some(Value::String(one)) => one == person,
            _ => false,
        }
    }

    /// Drops the ghosts too old to count; true when some went.
    fn expire(&mut self, now: u64) -> bool {
        let limit = self.limit();
        if limit == 0 || now == 0 {
            return false;
        }
        let before = self.ghosts.len();
        self.ghosts.retain(|ghost| now.saturating_sub(ghost.at) <= limit);
        self.ghosts.len() != before
    }

    fn mark(&self) -> PlaceMark {
        // No ghosts, or the indicator switched off: the button leaves the rail.
        if self.ghosts.is_empty() || !self.host.boolean("show_indicator") {
            return PlaceMark::rail_item(ACTION).hidden(true);
        }
        let mut mark = PlaceMark::rail_item(ACTION).icon(&self.host.string("icon")).unread(self.host.boolean("question_dot") && self.ghosts.iter().any(|g| g.question));
        if self.host.boolean("badge") && !self.ghosts.is_empty() {
            mark = mark.badge(MemberBadge::new(&self.ghosts.len().to_string(), "accent"));
        }
        let names: Vec<&str> = self.ghosts.iter().map(|g| g.name.as_str()).collect();
        let words = if self.host.boolean("tooltip_names") || names.is_empty() { tooltip(&names) } else { format!("{} Ghosted Users", names.len()) };
        mark.tooltip(&ui::clip(&words, 190))
    }

    fn draw(&mut self) {
        let mark = self.mark();
        let now = mark.request().payload.clone();
        if self.shown.as_ref() == Some(&now) {
            return;
        }
        mark.send();
        self.shown = Some(now);
    }

    /// A hidden-eye badge on each waiting DM's row (host-r19: `ui.mark_row` reaches DM rows), and back off the rest.
    fn mark_rows(&mut self) {
        let wanted: Vec<(String, bool)> = if self.host.boolean("dm_marks") { self.ghosts.iter().map(|ghost| (ghost.room.clone(), ghost.question)).collect() } else { Vec::new() };
        for room in std::mem::take(&mut self.badged) {
            if !wanted.iter().any(|(wanted, _)| *wanted == room) {
                rows::clear(Some(&room)).done();
            }
        }
        for (room, question) in &wanted {
            let tone = if *question { "accent" } else { "muted" };
            if RowMark::room(room).badge(MemberBadge::new("", tone).icon("eye-off")).tooltip(if *question { "Waiting on you, and it asks something" } else { "Waiting on you" }).send() {
                self.badged.push(room.clone());
            }
        }
    }

    /// Something changed: save, redraw, and keep the age timer going.
    fn changed(&mut self) {
        self.save();
        self.draw();
        self.mark_rows();
        self.arm();
    }

    fn arm(&self) {
        if self.limit() > 0 && !self.ghosts.is_empty() {
            let _ = timers::after(60_000, EXPIRE);
        }
    }

    fn remove(&mut self, room: &str) -> bool {
        let before = self.ghosts.len();
        self.ghosts.retain(|ghost| ghost.room != room);
        self.ghosts.len() != before
    }

    fn message(&mut self, event: &Event, edited: bool) {
        let Some(room) = event.room().filter(|room| room.starts_with(DM_PREFIX)).map(str::to_owned) else { return };
        let Some(message) = event.message() else { return };
        self.load();
        let group = !edited && self.host.boolean("exclude_groups") && is_group(&room);
        if edited {
            // Only the question mark can change, and only for the message that is waiting.
            let question = message.body.contains('?');
            if let Some(ghost) = self.ghosts.iter_mut().find(|g| g.room == room && g.message == message.id && g.question != question) {
                ghost.question = question;
                self.changed();
            }
            return;
        }
        let gone = if event.is_own() || message.author.own {
            self.remove(&room)
        } else if group || (self.host.boolean("ignore_bots") && message.author.bot) || self.exempt(&message.author.id) {
            self.remove(&room)
        } else {
            let ghost = Ghost {
                room: room.clone(),
                person: message.author.id.clone(),
                name: message.author.display_name.clone().filter(|n| !n.is_empty()).unwrap_or_else(|| message.author.name.clone()),
                avatar: message.author.avatar.clone().unwrap_or_default(),
                message: message.id.clone(),
                at: if message.at > 0 { message.at } else { event.at() },
                question: message.body.contains('?'),
            };
            self.remove(&room);
            self.ghosts.push(ghost);
            if self.ghosts.len() > MOST {
                self.ghosts.remove(0);
            }
            true
        };
        if gone {
            let now = event.at();
            self.expire(now);
            self.changed();
        }
    }

    fn list(&mut self) {
        let now = kit::now_ms();
        if self.expire(now) {
            self.changed();
        }
        let mut rows = vec![ui::row([ui::title(&format!("Ghosted Users ({})", self.ghosts.len()))])];
        if self.ghosts.is_empty() {
            rows.push(ui::row([ui::empty_state("smile", "No ghosts here!", "Every DM you have heard from has your answer.")]));
            rows.push(ui::dialog_buttons(None, ("close", "Close"), "primary"));
        } else {
            for ghost in &self.ghosts {
                let id = channel(&ghost.room);
                let sub = if ghost.question { format!("Asked something, {}", ago(now, ghost.at)) } else { ago(now, ghost.at) };
                rows.push(ui::row([ui::list_row(&ghost.avatar, &ghost.name, &sub, true, [ui::button(&format!("open.{id}"), "Open"), ui::ghost(&format!("clear.{id}"), "Clear")])]));
            }
            rows.push(ui::dialog_buttons(Some(("close", "Close")), ("clear_all", "Clear all"), "primary"));
        }
        ui::dialog(ui::tree(rows));
    }

    fn room_of(&self, id: &str) -> Option<String> {
        self.ghosts.iter().find(|g| channel(&g.room) == id).map(|g| g.room.clone())
    }
}

impl Plugin for Ghosted {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        self.load();
        if self.expire(kit::now_ms()) {
            self.save();
        }
        self.draw();
        self.arm();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        if self.host.absorb(ctx).touched() {
            self.load();
            self.expire(kit::now_ms());
            self.shown = None;
            self.draw();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        match event.kind().as_str() {
            "message_create" => self.message(&event, false),
            "message_update" => self.message(&event, true),
            _ => {}
        }
        Ok(())
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag == EXPIRE {
            self.load();
            if self.expire(kit::now_ms()) {
                self.save();
                self.draw();
            }
            self.arm();
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        self.load();
        match input {
            Input::Menu { action, .. } if action == ACTION => self.list(),
            Input::Menu { action, target } if action == "unghost" => {
                if self.remove(&target) {
                    self.changed();
                    ui::toast_icon("Unghosted", "eye");
                } else {
                    ui::toast_icon("Nobody is waiting on this conversation", "smile");
                }
            }
            Input::Widget { slot, id, .. } if slot == "dialog" => {
                if id == "close" {
                    ui::clear_slot("dialog");
                } else if id == "clear_all" {
                    self.ghosts.clear();
                    self.changed();
                    self.list();
                } else if let Some(channel) = id.strip_prefix("clear.") {
                    if let Some(room) = self.room_of(channel) {
                        self.remove(&room);
                        self.changed();
                    }
                    self.list();
                } else if let Some(channel) = id.strip_prefix("open.")
                    && let Some(room) = self.room_of(channel)
                {
                    ui::clear_slot("dialog");
                    kit::post(method::DISCORD_OPEN_ROOM, json!({ "room": room }));
                }
            }
            _ => {}
        }
    }
}

yapfast_plugin!(Ghosted);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tooltip_names_up_to_five() {
        assert_eq!(tooltip(&[]), "No Ghosted Users");
        assert_eq!(tooltip(&["Ada", "Bo"]), "Ada, Bo");
        assert_eq!(tooltip(&["a", "b", "c", "d", "e"]), "a, b, c, d, e");
        assert_eq!(tooltip(&["a", "b", "c", "d", "e", "f"]), "6 Ghosted Users");
    }

    #[test]
    fn ages_read_plainly() {
        assert_eq!(ago(120_000, 0), "2 min ago");
        assert_eq!(ago(60_000, 0), "1 min ago");
        assert_eq!(ago(3_600_000, 0), "1 hour ago");
        assert_eq!(ago(3 * 86_400_000, 0), "3 days ago");
    }

    #[test]
    fn a_room_is_named_by_its_channel() {
        assert_eq!(channel("discord:@me:55"), "55");
    }
}
