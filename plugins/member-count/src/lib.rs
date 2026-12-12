//! MemberCount: how many members a server has, how many are online, how many are in voice.
//!
//! A port of Vencord's MemberCount (GPL-3.0-or-later, Ven, Commandtechno, Apexo; Equicord's copy is
//! the same). The original draws a widget at the top of the member list and in the server tooltip:
//! a green dot with the online count, a hollow circle with the total, a voice icon with how many
//! are in voice. Yapfast sends a plugin no member list header to draw in, so the counts are the
//! server tile's tooltip (`ui.mark_place`), optionally a number on the tile, and a dialog from
//! the server's menus. The total is `servers.details` `member_count`, the online count is the
//! open server's member list (`people.members`), the voice count is the people `rooms.list`
//! shows in the server's voice channels.

use std::collections::{HashMap, HashSet, VecDeque};

use kit::rail::{self, PlaceMark, Spot};
use kit::text::discord_id;
use kit::{Host, MemberBadge, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const REFRESH: &str = "refresh";
const PUMP: &str = "pump";
const ONLINE: &str = "online";
const VOICE: &str = "voice";
/// Servers read per tick while the totals fill, as the rail reads of Server Info do.
const PER_TICK: usize = 5;
const TICK_MS: u64 = 400;

/// The settings page's sections.
pub const SECTIONS: &[(&str, &[&str])] = &[
    ("Where it shows", &["tooltip", "menu_row", "rail_badge"]),
    ("What it counts", &["show_online", "show_total", "voice_activity", "tooltip_voice", "count_idle", "count_dnd"]),
    ("Numbers", &["number_style", "refresh_seconds"]),
];

/// `12,345` (every locale the original's `Intl.NumberFormat` could pick shares the grouping the
/// host's default English does) or `12.3K`.
pub fn number(n: u64, style: &str) -> String {
    if style == "compact" && n >= 1000 {
        let (value, unit) = if n >= 1_000_000_000 {
            (n as f64 / 1e9, "B")
        } else if n >= 1_000_000 {
            (n as f64 / 1e6, "M")
        } else {
            (n as f64 / 1e3, "K")
        };
        let text = if value < 10.0 { format!("{value:.1}") } else { format!("{value:.0}") };
        return format!("{}{unit}", text.strip_suffix(".0").unwrap_or(&text));
    }
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Whether a presence counts as online under the two switches.
pub fn counts(presence: &str, idle: bool, dnd: bool) -> bool {
    match presence {
        "online" => true,
        "idle" => idle,
        "dnd" => dnd,
        _ => false,
    }
}

#[derive(Default)]
struct MemberCount {
    host: Host,
    started: bool,
    /// Bare id, name.
    servers: Vec<(String, String)>,
    asked_servers: bool,
    /// Bare id -> `member_count`.
    totals: HashMap<String, u64>,
    /// Bare id -> how many of its member list were online when last read.
    online: HashMap<String, u64>,
    /// Bare id -> people in its voice channels.
    voice: HashMap<String, u64>,
    queue: VecDeque<String>,
    asked: HashSet<String>,
    pumping: bool,
    /// The server the dialog shows.
    shown: Option<String>,
    /// What each tile was last given, so a same mark isn't sent twice.
    marks: HashMap<String, Value>,
}

impl MemberCount {
    fn style(&self) -> String {
        self.host.string("number_style")
    }

    fn fmt(&self, n: u64) -> String {
        number(n, &self.style())
    }

    fn start(&mut self) {
        if self.started {
            return;
        }
        self.started = true;
        self.host.load(MANIFEST);
        self.host.read_all();
        self.read_servers();
        self.read_online();
        self.read_voice();
        let _ = timers::after(u64::from(self.refresh()) * 1000, REFRESH);
    }

    fn refresh(&self) -> u32 {
        self.host.integer("refresh_seconds").clamp(15, 600) as u32
    }

    /// Whether a total is wanted for the tiles.
    fn wants_totals(&self) -> bool {
        (self.host.boolean("tooltip") && self.host.boolean("show_total")) || self.host.string("rail_badge") == "total"
    }

    fn read_servers(&mut self) {
        if self.asked_servers {
            return;
        }
        self.asked_servers = true;
        if let Some(answer) = self.host.ask("servers.list", json!({}), "servers") {
            self.reply("servers", &answer);
        }
    }

    fn read_details(&mut self, id: &str) {
        let tag = format!("about:{id}");
        if let Some(answer) = self.host.ask("servers.details", json!({ "server": id }), &tag) {
            self.reply(&tag, &answer);
        }
    }

    fn read_online(&mut self) {
        if let Some(answer) = self.host.ask("people.members", json!({}), ONLINE) {
            self.reply(ONLINE, &answer);
        }
    }

    fn read_voice(&mut self) {
        if let Some(answer) = self.host.ask("rooms.list", json!({}), VOICE) {
            self.reply(VOICE, &answer);
        }
    }

    fn pump_on(&mut self) {
        if !self.pumping && !self.queue.is_empty() {
            self.pumping = true;
            let _ = timers::after(0, PUMP);
        }
    }

    fn queue_totals(&mut self) {
        if !self.wants_totals() {
            return;
        }
        let ids: Vec<String> = self.servers.iter().map(|(id, _)| id.clone()).collect();
        for id in ids {
            if !self.totals.contains_key(&id) && self.asked.insert(id.clone()) {
                self.queue.push_back(id);
            }
        }
        self.pump_on();
    }

    fn reply(&mut self, tag: &str, answer: &HostReturn) {
        let HostReturn::Ok(value) = answer else { return };
        match tag {
            "servers" => {
                if let Value::Array(list) = value {
                    self.servers = list
                        .iter()
                        .filter_map(|one| {
                            let id = one["id"].as_str().and_then(discord_id)?.to_owned();
                            Some((id, one["name"].as_str().unwrap_or_default().to_owned()))
                        })
                        .collect();
                    self.queue_totals();
                    self.draw();
                }
            }
            ONLINE => {
                if let Value::Array(list) = value {
                    let (idle, dnd) = (self.host.boolean("count_idle"), self.host.boolean("count_dnd"));
                    let mut server = None;
                    let mut count = 0;
                    for one in list {
                        if let Some(id) = one["server"].as_str().and_then(discord_id) {
                            server = Some(id.to_owned());
                        }
                        if counts(one["presence"].as_str().unwrap_or("offline"), idle, dnd) {
                            count += 1;
                        }
                    }
                    if let Some(server) = server {
                        self.online.insert(server, count);
                        self.draw();
                    }
                }
            }
            VOICE => {
                if let Value::Array(list) = value {
                    let mut now: HashMap<String, u64> = HashMap::new();
                    for room in list {
                        if let Some(server) = room["server"].as_str().and_then(discord_id) {
                            let here = room["voice"].as_array().map_or(0, Vec::len) as u64;
                            *now.entry(server.to_owned()).or_default() += here;
                        }
                    }
                    self.voice = now;
                    self.draw();
                }
            }
            _ => {
                if let Some(id) = tag.strip_prefix("about:") {
                    if let Some(count) = value["member_count"].as_u64() {
                        self.totals.insert(id.to_owned(), count);
                        self.draw();
                    }
                }
            }
        }
    }

    /// The counts of one server as words, the order the original's widget has them.
    fn lines(&self, id: &str, dialog: bool) -> Vec<String> {
        let mut out = Vec::new();
        if self.host.boolean("show_online") {
            let online = self.online.get(id).map_or_else(|| "?".to_owned(), |n| self.fmt(*n));
            out.push(if dialog { format!("{online} online in this channel") } else { format!("{online} online") });
        }
        if self.host.boolean("show_total")
            && let Some(total) = self.totals.get(id)
        {
            out.push(if dialog { format!("{} total server members", self.fmt(*total)) } else { format!("{} members", self.fmt(*total)) });
        }
        let in_voice = self.voice.get(id).copied().unwrap_or(0);
        let wants_voice = if dialog { self.host.boolean("voice_activity") } else { self.host.boolean("tooltip_voice") };
        if wants_voice && in_voice > 0 {
            out.push(if dialog { format!("{} members in voice", self.fmt(in_voice)) } else { format!("{} in voice", self.fmt(in_voice)) });
        }
        out
    }

    fn mark_of(&self, id: &str) -> PlaceMark {
        let mut mark = PlaceMark::server(id);
        if self.host.boolean("tooltip") {
            mark = mark.tooltip(&self.lines(id, false).join("\n"));
        }
        let badge = match self.host.string("rail_badge").as_str() {
            "total" => self.totals.get(id).map(|n| (*n, "normal")),
            "online" => self.online.get(id).map(|n| (*n, "success")),
            "voice" => self.voice.get(id).filter(|n| **n > 0).map(|n| (*n, "accent")),
            _ => None,
        };
        if let Some((n, tone)) = badge {
            mark = mark.badge(MemberBadge::new(&self.fmt(n), tone));
        }
        mark
    }

    /// Gives every tile its mark, and the dialog its numbers.
    fn draw(&mut self) {
        let ids: Vec<String> = self.servers.iter().map(|(id, _)| id.clone()).collect();
        for id in ids {
            let mark = self.mark_of(&id);
            if mark.is_empty() {
                if self.marks.remove(&id).is_some() {
                    let _ = rail::clear(Spot::Server, &id).call();
                }
                continue;
            }
            let payload = mark.request().payload.clone();
            if self.marks.get(&id) != Some(&payload) {
                mark.send();
                self.marks.insert(id, payload);
            }
        }
        self.draw_dialog();
    }

    fn name_of(&self, id: &str) -> String {
        self.servers.iter().find(|(one, _)| one == id).map_or_else(|| "This server".to_owned(), |(_, name)| name.clone())
    }

    fn draw_dialog(&self) {
        let Some(id) = &self.shown else { return };
        let online = self.online.get(id).map_or_else(|| "?".to_owned(), |n| self.fmt(*n));
        let mut rows = vec![ui::row([ui::title("Member count")]), ui::row([ui::muted(&self.name_of(id))])];
        // The original's icon and its number in the icon's colour; the words are its tooltip, here said out.
        let line = |rows: &mut Vec<Value>, icon: &str, number: String, tone: &str, words: &str| {
            let rest = words.strip_prefix(number.as_str()).unwrap_or(words).trim().to_owned();
            rows.push(ui::row([ui::glyph(icon, tone), ui::toned(ui::text(&format!("**{number}**")), tone), ui::muted(&rest)]));
        };
        if self.host.boolean("show_online") {
            line(&mut rows, "users", online.clone(), "success", &format!("{online} online in this channel"));
        }
        if self.host.boolean("show_total") {
            match self.totals.get(id) {
                Some(total) => line(&mut rows, "users", self.fmt(*total), "muted", &format!("{} total server members", self.fmt(*total))),
                None => rows.push(ui::row([ui::spinner("Reading the member count")])),
            }
        }
        let in_voice = self.voice.get(id).copied().unwrap_or(0);
        if self.host.boolean("voice_activity") && in_voice > 0 {
            line(&mut rows, "headphones", self.fmt(in_voice), "muted", &format!("{} members in voice", self.fmt(in_voice)));
        }
        if self.online.get(id).is_none() && self.host.boolean("show_online") {
            rows.push(ui::row([ui::muted("Open this server to count who is online: Yapfast reads that from its member list.")]));
        }
        ui::dialog(ui::tree(rows));
    }

    fn open(&mut self, target: &str) {
        let id = discord_id(target).unwrap_or(target).to_owned();
        self.shown = Some(id.clone());
        self.read_servers();
        self.read_voice();
        if !self.totals.contains_key(&id) {
            self.read_details(&id);
        }
        self.draw_dialog();
    }

    fn pump(&mut self) {
        for _ in 0..PER_TICK {
            let Some(id) = self.queue.pop_front() else { break };
            self.read_details(&id);
        }
        if self.queue.is_empty() {
            self.pumping = false;
        } else {
            let _ = timers::after(TICK_MS, PUMP);
        }
    }

    /// A setting changed: what the tiles should hold may have.
    fn settings_changed(&mut self) {
        self.queue_totals();
        self.marks.clear();
        let _ = rail::clear_list(Spot::Server).call();
        self.read_online();
        self.draw();
    }
}

impl Plugin for MemberCount {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.start();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        self.start();
        let answers = self.host.absorb(ctx);
        for (tag, answer) in &answers.replies {
            self.reply(tag, answer);
        }
        if answers.touched() {
            self.settings_changed();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        self.start();
        match event.kind().as_str() {
            // The member list fills a moment after the room opens, then moves with presences.
            "room_selected" => {
                self.read_online();
                let _ = timers::after(2000, ONLINE);
            }
            "presence" => {
                let _ = timers::after(3000, ONLINE);
            }
            "voice_join" | "voice_leave" => {
                let _ = timers::after(1000, VOICE);
            }
            _ => {}
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        self.start();
        match input {
            Input::Menu { action, target } if action == "count" => self.open(&target),
            Input::Dismissed { slot } if slot == "dialog" => self.shown = None,
            Input::Widget { slot, id, .. } if slot == "settings.page" && id == "#opened" => {
                kit::form::show(Some("Yapfast shows these counts on a server's tile and in its menu: it has no member list header for a plugin to draw in."), SECTIONS);
            }
            _ => {}
        }
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        match tag {
            REFRESH => {
                self.read_online();
                self.read_voice();
                for (id, _) in self.servers.clone() {
                    self.totals.remove(&id);
                    self.asked.remove(&id);
                }
                self.queue_totals();
                let _ = timers::after(u64::from(self.refresh()) * 1000, REFRESH);
            }
            PUMP => self.pump(),
            ONLINE => self.read_online(),
            VOICE => self.read_voice(),
            _ => {}
        }
        Ok(())
    }
}

yapfast_plugin!(MemberCount);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_parses_and_every_setting_has_a_place() {
        let manifest: Value = yapfast_pdk::json::from_str(MANIFEST).expect("the manifest is JSON");
        assert!(manifest["settings"].as_array().unwrap().len() >= 10);
        assert!(kit::form::missing(MANIFEST, SECTIONS).is_empty(), "{:?}", kit::form::missing(MANIFEST, SECTIONS));
    }

    #[test]
    fn numbers_group_or_shorten() {
        assert_eq!(number(12_345, "full"), "12,345");
        assert_eq!(number(999, "full"), "999");
        assert_eq!(number(1_234_567, "full"), "1,234,567");
        assert_eq!(number(12_345, "compact"), "12K");
        assert_eq!(number(1_200, "compact"), "1.2K");
        assert_eq!(number(2_000, "compact"), "2K");
        assert_eq!(number(3_400_000, "compact"), "3.4M");
        assert_eq!(number(500, "compact"), "500");
    }

    #[test]
    fn online_counts_follow_the_switches() {
        assert!(counts("online", false, false));
        assert!(counts("idle", true, false));
        assert!(!counts("idle", false, true));
        assert!(counts("dnd", false, true));
        assert!(!counts("offline", true, true));
    }
}
