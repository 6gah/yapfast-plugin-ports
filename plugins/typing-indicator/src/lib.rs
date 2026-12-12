//! Typing Indicator: a channel's row shows that someone is typing in it.
//!
//! A port of Vencord's TypingIndicator (GPL-3.0-or-later, Nuckyz, fawn, Sqaaakoi; Equicord's copy
//! is the same code). The original draws the typists' avatars and Discord's three animated dots on
//! a channel's row; here the `typing` event marks that row with `ui.mark_row` (an icon badge, a
//! count, a tooltip naming them). Discord sends no "stopped typing", so each typist is kept for
//! the hold time and dropped by a one-second timer that runs only while someone is typing, or when
//! their message arrives. Direct messages already show Yapfast's own typing dots, so only server
//! channels are marked.

use kit::rows::RowMark;
use kit::{Host, MemberBadge, PlaceMark, rail, rows};
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const SWEEP: &str = "sweep";
/// How long a room's muted flag is trusted before `rooms.get` is asked again.
const MUTED_FOR_MS: u64 = 30_000;

#[derive(Clone, Debug, PartialEq)]
struct Typist {
    room: String,
    person: String,
    name: String,
    /// Seconds left before the person stops counting.
    left: u32,
}

#[derive(Default)]
struct TypingIndicator {
    host: Host,
    typing: Vec<Typist>,
    /// The room that is open now.
    open: String,
    /// People the account blocked.
    blocked: Vec<String>,
    /// room -> (muted, when it was asked).
    muted: Vec<(String, bool, u64)>,
    /// What each room and server last said, so an unchanged state sends nothing.
    shown_rows: Vec<(String, Value)>,
    shown_tiles: Vec<(String, Value)>,
}

/// The bare id of a person or of the id's last part: `discord:12` and `12` are the same person.
fn bare(id: &str) -> &str {
    id.rsplit(':').next().unwrap_or(id)
}

/// A server channel's room id (`discord:<server>:<channel>`), not a DM's.
fn server_of(room: &str) -> Option<String> {
    let mut parts = room.split(':');
    let (net, server, channel) = (parts.next()?, parts.next()?, parts.next()?);
    (net == "discord" && server != "@me" && !channel.is_empty()).then(|| format!("{net}:{server}"))
}

/// Discord's own wording for who is typing.
fn sentence(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [a] => format!("{a} is typing..."),
        [a, b] => format!("{a} and {b} are typing..."),
        [a, b, c] => format!("{a}, {b}, and {c} are typing..."),
        _ => "Several people are typing...".to_owned(),
    }
}

impl TypingIndicator {
    fn hold(&self) -> u32 {
        self.host.integer("hold_seconds").clamp(3, 30) as u32
    }

    fn ignored(&self, person: &str) -> bool {
        let one = |id: &str| bare(id) == bare(person);
        match self.host.setting("ignored_people") {
            Some(Value::Array(list)) => list.iter().filter_map(Value::as_str).any(one),
            Some(Value::String(id)) => one(&id),
            _ => false,
        }
    }

    fn is_muted(&mut self, room: &str) -> bool {
        let now = kit::now_ms();
        if let Some((_, muted, at)) = self.muted.iter().find(|(r, ..)| r == room)
            && now.saturating_sub(*at) < MUTED_FOR_MS
        {
            return *muted;
        }
        let muted = match (kit::request::Request::new(method::ROOMS_GET, json!({ "room": room }))).call() {
            yapfast_pdk::call::HostReturn::Ok(value) => value["muted"].as_bool().unwrap_or(false),
            _ => false,
        };
        self.muted.retain(|(r, ..)| r != room);
        self.muted.push((room.to_owned(), muted, now));
        muted
    }

    /// The typists a room shows now, each person once, in the order they began.
    fn shown_people(&mut self, room: &str) -> Vec<Typist> {
        if !self.host.boolean("include_current_channel") && room == self.open {
            return Vec::new();
        }
        let blocked_ok = self.host.boolean("include_blocked_users");
        let mut people: Vec<Typist> = Vec::new();
        for one in self.typing.iter().filter(|one| one.room == room) {
            if !people.iter().any(|seen| seen.person == one.person) && (blocked_ok || !self.blocked.iter().any(|b| bare(b) == bare(&one.person))) {
                people.push(one.clone());
            }
        }
        if !people.is_empty() && !self.host.boolean("include_muted_channels") && self.is_muted(room) {
            return Vec::new();
        }
        people
    }

    fn badge(&self, count: usize) -> MemberBadge {
        let tone = self.host.string("tone");
        let words = if self.host.string("indicator_mode") == "dots" { String::new() } else { count.to_string() };
        let badge = MemberBadge::new(&words, &tone);
        if self.host.string("indicator_mode") == "avatars" { badge } else { badge.icon(&self.host.string("icon")) }
    }

    fn tooltip(&self, people: &[Typist]) -> String {
        let names: Vec<&str> = people.iter().map(|one| one.name.as_str()).collect();
        sentence(&names)
    }

    /// Marks every room with typists and takes the mark off the rest.
    fn draw(&mut self) {
        let mut rooms: Vec<String> = Vec::new();
        for one in &self.typing {
            if !rooms.contains(&one.room) {
                rooms.push(one.room.clone());
            }
        }
        let mut rows_now: Vec<(String, Value)> = Vec::new();
        let mut tiles: Vec<(String, usize, String)> = Vec::new();
        for room in &rooms {
            let people = self.shown_people(room);
            if people.is_empty() {
                continue;
            }
            let mut mark = RowMark::room(room).badge(self.badge(people.len()));
            if self.host.boolean("tooltip") {
                mark = mark.tooltip(&self.tooltip(&people));
            }
            rows_now.push((room.clone(), mark.request().payload));
            if self.host.boolean("server_tiles")
                && let Some(server) = server_of(room)
            {
                match tiles.iter_mut().find(|(s, ..)| *s == server) {
                    Some(entry) => entry.1 += people.len(),
                    None => tiles.push((server, people.len(), self.tooltip(&people))),
                }
            }
        }
        for (room, payload) in &rows_now {
            if !self.shown_rows.iter().any(|(r, p)| r == room && p == payload) {
                kit::request::Request::new(method::UI_MARK_ROW, payload.clone()).done();
            }
        }
        for (room, _) in &self.shown_rows {
            if !rows_now.iter().any(|(r, _)| r == room) {
                rows::clear(Some(room)).done();
            }
        }
        self.shown_rows = rows_now;
        let mut tiles_now: Vec<(String, Value)> = Vec::new();
        for (server, count, tooltip) in tiles {
            let mut mark = PlaceMark::server(&server).badge(self.badge(count));
            if self.host.boolean("tooltip") {
                mark = mark.tooltip(&tooltip);
            }
            let payload = mark.request().payload;
            if !self.shown_tiles.iter().any(|(s, p)| *s == server && *p == payload) {
                mark.send();
            }
            tiles_now.push((server, payload));
        }
        for (server, _) in &self.shown_tiles {
            if !tiles_now.iter().any(|(s, _)| s == server) {
                rail::clear(rail::Spot::Server, server).done();
            }
        }
        self.shown_tiles = tiles_now;
    }

    fn typed(&mut self, room: &str, person: &str, name: &str) {
        if server_of(room).is_none() || person.is_empty() || self.ignored(person) {
            return;
        }
        let left = self.hold();
        match self.typing.iter_mut().find(|one| one.room == room && one.person == person) {
            Some(one) => {
                one.left = left;
                if !name.is_empty() {
                    one.name = name.to_owned();
                }
            }
            None => self.typing.push(Typist {
                room: room.to_owned(),
                person: person.to_owned(),
                name: if name.is_empty() { "Someone".into() } else { name.to_owned() },
                left,
            }),
        }
        let _ = timers::after(1000, SWEEP);
        self.draw();
    }

    fn sent(&mut self, room: &str, person: &str) {
        let before = self.typing.len();
        self.typing.retain(|one| !(one.room == room && one.person == person));
        if self.typing.len() != before {
            self.draw();
        }
    }

    fn ask_blocked(&mut self) {
        if let Some(answer) = self.host.ask(method::PEOPLE_BLOCKED, json!({}), "blocked") {
            self.read_blocked(&answer);
        }
    }

    fn read_blocked(&mut self, answer: &yapfast_pdk::call::HostReturn) {
        if let yapfast_pdk::call::HostReturn::Ok(Value::Array(list)) = answer {
            self.blocked = list.iter().filter_map(|one| one["id"].as_str().map(str::to_owned)).collect();
        }
    }
}

impl Plugin for TypingIndicator {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        self.ask_blocked();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        for (tag, answer) in &answers.replies {
            if tag == "blocked" {
                self.read_blocked(answer);
            }
        }
        if answers.touched() || !answers.replies.is_empty() {
            self.muted.clear();
            self.shown_rows.clear();
            self.shown_tiles.clear();
            rows::clear(None).done();
            rail::clear_list(rail::Spot::Server).done();
            self.draw();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        let room = event.room().unwrap_or_default().to_owned();
        match event.kind().as_str() {
            "room_selected" => {
                self.open = room;
                self.draw();
            }
            "typing" if !event.is_own() => {
                let author = event.author().unwrap_or_default().to_owned();
                let payload = event.payload();
                let person = payload["person"].as_str().map(str::to_owned).unwrap_or(author);
                let name = payload["name"].as_str().unwrap_or_default().to_owned();
                self.typed(&room, &person, &name);
            }
            "message_create" if !event.is_own() => {
                let author = event.author().unwrap_or_default().to_owned();
                self.sent(&room, &author);
            }
            _ => {}
        }
        Ok(())
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag != SWEEP {
            return Ok(());
        }
        for one in &mut self.typing {
            one.left = one.left.saturating_sub(1);
        }
        self.typing.retain(|one| one.left > 0);
        self.draw();
        if !self.typing.is_empty() {
            let _ = timers::after(1000, SWEEP);
        }
        Ok(())
    }
}

yapfast_plugin!(TypingIndicator);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_parses() {
        let manifest: Value = yapfast_pdk::json::from_str(MANIFEST).expect("the manifest is JSON");
        assert!(manifest["settings"].is_array());
    }

    #[test]
    fn discord_wording() {
        assert_eq!(sentence(&["Ada"]), "Ada is typing...");
        assert_eq!(sentence(&["Ada", "Bo"]), "Ada and Bo are typing...");
        assert_eq!(sentence(&["A", "B", "C"]), "A, B, and C are typing...");
        assert_eq!(sentence(&["A", "B", "C", "D"]), "Several people are typing...");
    }

    #[test]
    fn rooms_and_ids() {
        assert_eq!(server_of("discord:1:2").as_deref(), Some("discord:1"));
        assert_eq!(server_of("discord:@me:2"), None);
        assert_eq!(bare("discord:42"), "42");
    }
}
