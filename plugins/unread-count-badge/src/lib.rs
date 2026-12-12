//! Unread Count Badge: how many messages a channel or DM has not been read, after its name in the sidebar.
//!
//! Re-implemented from the behaviour of Equicord's UnreadCountBadge (GPL-3.0-or-later, Joona); no code of it is
//! used. Discord tells Yapfast only whether a room is unread (`rooms.list` `unread`, a 1), not how many, so the
//! plugin counts the messages that arrive while Yapfast runs and shows that; a room already unread when it
//! started says `1+`. The number is a badge on the row (`ui.mark_row`).

use std::collections::{HashMap, HashSet};

use kit::look::BadgeLook;
use kit::rows::{self, RowMark};
use kit::{Host, MemberBadge};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// What the badge says: the count, capped at `99+` when asked, `1+` for a room that was unread before the count began.
pub fn label(counted: u32, limit: bool) -> String {
    match counted {
        0 => "1+".to_owned(),
        n if limit && n > 99 => "99+".to_owned(),
        n => n.to_string(),
    }
}

/// Whether a room gets a badge at all.
pub fn wanted(muted: bool, show_muted: bool, direct: bool, dms: bool) -> bool {
    (show_muted || !muted) && (dms || !direct)
}

#[derive(Default)]
struct Unread {
    host: Host,
    /// Messages seen arriving per unread room.
    counted: HashMap<String, u32>,
    /// The rooms carrying a badge now.
    marked: HashSet<String>,
    open: String,
}

impl Unread {
    fn look(&self) -> BadgeLook {
        BadgeLook::parse(&self.host.string("look")).unwrap_or(BadgeLook::Solid)
    }

    fn mark(&mut self, room: &str, direct: bool, muted: bool) {
        let show = wanted(muted, self.host.boolean("show_muted"), direct, self.host.boolean("dms"));
        if !show || room == self.open {
            return self.unmark(room);
        }
        let text = label(self.counted.get(room).copied().unwrap_or(0), self.host.boolean("limit"));
        let badge = MemberBadge::new(&text, &self.host.string("tone")).look(self.look());
        if RowMark::room(room).badge(badge).send() {
            self.marked.insert(room.to_owned());
        }
    }

    fn unmark(&mut self, room: &str) {
        if self.marked.remove(room) {
            rows::clear(Some(room)).done();
        }
    }

    /// Looks at the sidebar's rooms: an unread one gets its badge, one that was read elsewhere loses its count.
    fn refresh(&mut self) {
        let HostReturn::Ok(Value::Array(list)) = kit::request::Request::new(method::ROOMS_LIST, json!({})).call() else { return };
        for room in &list {
            let Some(id) = room["id"].as_str() else { continue };
            let unread = room["unread"].as_u64().unwrap_or(0) > 0 || room["mentions"].as_u64().unwrap_or(0) > 0;
            if unread {
                self.mark(id, room["dm"].as_bool().unwrap_or(false), room["muted"].as_bool().unwrap_or(false));
            } else {
                self.counted.remove(id);
                self.unmark(id);
            }
        }
    }
}

impl Plugin for Unread {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        if let Ok(HostReturn::Ok(room)) = yapfast_pdk::call::send(method::ROOMS_SELECTED, json!({})) {
            self.open = room["id"].as_str().unwrap_or_default().to_owned();
        }
        self.refresh();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        if self.host.absorb(ctx).touched() {
            self.refresh();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        match event.kind().to_string().as_str() {
            "room_selected" => {
                self.open = event.room().unwrap_or_default().to_owned();
                self.counted.remove(&self.open);
                let open = self.open.clone();
                self.unmark(&open);
                self.refresh();
            }
            "message_create" => {
                let Some(room) = event.room().map(str::to_owned) else { return Ok(()) };
                if event.is_own() || room == self.open {
                    return Ok(());
                }
                *self.counted.entry(room.clone()).or_insert(0) += 1;
                let (direct, muted) = match yapfast_pdk::call::send(method::ROOMS_GET, json!({ "room": room })) {
                    Ok(HostReturn::Ok(view)) => (view["dm"].as_bool().unwrap_or(false), view["muted"].as_bool().unwrap_or(false)),
                    _ => (room.starts_with("discord:@me"), false),
                };
                self.mark(&room, direct, muted);
            }
            _ => {}
        }
        Ok(())
    }
}

yapfast_plugin!(Unread);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_parses() {
        let manifest: Value = yapfast_pdk::json::from_str(super::MANIFEST).expect("the manifest is JSON");
        assert!(manifest["settings"].is_array());
    }

    #[test]
    fn the_label_counts_caps_and_admits_an_unknown_count() {
        assert_eq!(label(7, false), "7");
        assert_eq!(label(250, false), "250");
        assert_eq!(label(250, true), "99+");
        assert_eq!(label(99, true), "99");
        assert_eq!(label(0, true), "1+");
    }

    #[test]
    fn muted_rooms_and_dms_follow_their_switches() {
        assert!(wanted(false, false, false, true));
        assert!(!wanted(true, false, false, true));
        assert!(wanted(true, true, false, true));
        assert!(!wanted(false, false, true, false));
        assert!(wanted(false, false, true, true));
    }
}
