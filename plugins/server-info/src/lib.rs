//! Server Info: the facts about a server, from its menu.
//!
//! Re-implemented from the behaviour of Vencord's ServerInfo (a "Server Info"
//! row in the server's menu and header menu, opening a modal with the icon,
//! banner, owner, dates, boosts, counts) and BetterDiscord's ServerDetails
//! (the same facts in the server tile's tooltip); no code of either is used.
//! The facts come from `servers.details`, the name and icon from
//! `servers.list`, the owner's name from `people.get`. Yapfast's own server
//! card shows only the member and channel counts, so nothing it draws is
//! repeated beyond the counts, which are part of the same list.

use std::collections::{HashMap, HashSet, VecDeque};

use kit::rail::{self, PlaceMark, Spot};
use kit::server::{ServerAbout, about_answer};
use kit::text::discord_id;
use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// Servers read per tick while the rail tooltips fill.
const PER_TICK: usize = 5;

/// The page's sections.
pub const SECTIONS: &[(&str, &[&str])] = &[
    ("The dialog", &["show_icon", "show_banner"]),
    ("What it lists", &["owner", "creation_date", "join_date", "boosts", "members", "channels", "roles", "features"]),
    ("Dates", &["date_format", "show_time"]),
    ("Rail tooltip", &["rail_tooltip", "tip_owner", "tip_creation_date", "tip_join_date", "tip_boosts", "tip_members", "tip_channels", "tip_roles", "tip_features"]),
];

/// Discord's own look for a date (its `Timestamp` component, moment's calendar): `Today at 2:05 PM`,
/// `Yesterday at 2:05 PM`, `Last Friday at 2:05 PM` for the week before, else `03/03/2024` (day first outside
/// US English, which also writes the time on 24 hours). `now` is Unix milliseconds.
pub fn discord_date(ms: u64, now: u64, offset_minutes: i64, us: bool, time: bool) -> String {
    const WEEKDAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
    let local = |at: u64| at as i64 / 1000 + offset_minutes * 60;
    let (then, today) = (local(ms), local(now));
    let (then_day, today_day) = (then.div_euclid(86_400), today.div_euclid(86_400));
    let of_day = then.rem_euclid(86_400);
    let (h, m) = (of_day / 3600, of_day % 3600 / 60);
    let clock = if us { format!("{}:{m:02} {}", if h % 12 == 0 { 12 } else { h % 12 }, if h < 12 { "AM" } else { "PM" }) } else { format!("{h:02}:{m:02}") };
    // 1970-01-01 was a Thursday.
    let weekday = WEEKDAYS[(then_day + 4).rem_euclid(7) as usize];
    match today_day - then_day {
        0 => format!("Today at {clock}"),
        1 => format!("Yesterday at {clock}"),
        2..=6 => format!("Last {weekday} at {clock}"),
        _ => {
            let numeric = date(ms, offset_minutes, if us { "us" } else { "eu" }, false);
            if time { format!("{numeric} {clock}") } else { numeric }
        }
    }
}

/// `3 Mar 2024`, `Mar 3, 2024` or `2024-03-03` for Unix milliseconds shifted
/// by `offset_minutes`, with `14:05` after it when asked.
pub fn date(ms: u64, offset_minutes: i64, format: &str, time: bool) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let seconds = ms as i64 / 1000 + offset_minutes * 60;
    let days = seconds.div_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    let name = MONTHS[(month - 1) as usize];
    let day_part = match format {
        "mdy" => format!("{name} {day}, {year}"),
        "iso" => format!("{year}-{month:02}-{day:02}"),
        "us" => format!("{month:02}/{day:02}/{year}"),
        "eu" => format!("{day:02}/{month:02}/{year}"),
        _ => format!("{day} {name} {year}"),
    };
    if time {
        let of_day = seconds.rem_euclid(86_400);
        format!("{day_part} {:02}:{:02}", of_day / 3600, of_day % 3600 / 60)
    } else {
        day_part
    }
}

/// `1,234,567`.
pub fn grouped(n: u64) -> String {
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

fn plural(n: u64, one: &str, many: &str) -> String {
    format!("{} {}", grouped(n), if n == 1 { one } else { many })
}

/// The boosts line: `14 boosts, level 2`.
pub fn boosts_line(about: &ServerAbout) -> String {
    format!("{}, level {}", plural(u64::from(about.boosts), "boost", "boosts"), about.boost_tier)
}

/// The channels line: `5 text, 3 voice, 2 categories`.
pub fn channels_line(about: &ServerAbout) -> String {
    format!(
        "{}, {}, {}",
        grouped(u64::from(about.text_channels)) + " text",
        grouped(u64::from(about.voice_channels)) + " voice",
        plural(u64::from(about.categories), "category", "categories")
    )
}

/// What the server is, as short words, each with the tone a badge gives it.
pub fn features(about: &ServerAbout, now_ms: u64) -> Vec<(&'static str, &'static str)> {
    let mut out = Vec::new();
    if about.verified {
        out.push(("Verified", "success"));
    }
    if about.community {
        out.push(("Community", "accent"));
    }
    if about.age_restricted {
        out.push(("Age-restricted", "warning"));
    }
    if about.mfa {
        out.push(("Two-factor for moderators", "muted"));
    }
    if about.invites_disabled {
        out.push(("Invites off", "danger"));
    } else if about.invites_paused_until.is_some_and(|until| until > now_ms) {
        out.push(("Invites paused", "warning"));
    }
    out
}

#[derive(Default)]
struct ServerInfo {
    host: Host,
    started: bool,
    offset_minutes: i64,
    /// The system language is US English, as Discord's own dates tell.
    us: bool,
    /// `servers.list`: bare id, name, icon address.
    servers: Vec<(String, String, Option<String>)>,
    asked_servers: bool,
    about: HashMap<String, ServerAbout>,
    problems: HashMap<String, String>,
    owners: HashMap<String, String>,
    owner_asked: HashSet<String>,
    /// Owners `people.get` could not name (not a friend, not in the open member list).
    owner_failed: HashSet<String>,
    /// Owners already asked of `people.profile` for the dialog.
    owner_profiled: HashSet<String>,
    /// The server the dialog shows.
    shown: Option<String>,
    queue: VecDeque<String>,
    /// Servers whose details were asked for the rail already.
    fetched: HashSet<String>,
}

impl ServerInfo {
    fn start(&mut self) {
        if self.started {
            return;
        }
        self.started = true;
        self.host.load(MANIFEST);
        if let Some(HostReturn::Ok(locale)) = self.host.ask(method::APP_LOCALE, json!({}), "locale") {
            self.offset_minutes = locale["utc_offset_minutes"].as_i64().unwrap_or(0);
            self.us = locale["locale"].as_str().is_some_and(|l| l.eq_ignore_ascii_case("en-us"));
        }
        if self.host.boolean("rail_tooltip") {
            self.read_servers();
        }
    }

    fn when(&self, ms: u64) -> String {
        let format = self.host.string("date_format");
        if format == "discord" {
            return discord_date(ms, kit::now_ms(), self.offset_minutes, self.us, self.host.boolean("show_time"));
        }
        date(ms, self.offset_minutes, &format, self.host.boolean("show_time"))
    }

    fn name_of(&self, id: &str) -> String {
        self.servers.iter().find(|s| s.0 == id).map(|s| s.1.clone()).unwrap_or_else(|| format!("Server {id}"))
    }

    fn icon_of(&self, id: &str) -> String {
        self.servers
            .iter()
            .find(|s| s.0 == id)
            .and_then(|s| s.2.as_deref())
            .and_then(icon_src)
            .unwrap_or_default()
    }

    fn read_servers(&mut self) {
        if self.asked_servers {
            return;
        }
        self.asked_servers = true;
        if let Some(answer) = self.host.ask(method::SERVERS_LIST, json!({}), "servers") {
            self.reply("servers", answer);
        }
    }

    fn read_about(&mut self, id: &str) {
        let tag = format!("about:{id}");
        if let Some(answer) = self.host.ask(method::SERVERS_DETAILS, json!({ "server": id }), &tag) {
            self.reply(&tag, answer);
        }
    }

    fn open(&mut self, target: &str) {
        let id = discord_id(target).unwrap_or(target).to_owned();
        self.shown = Some(id.clone());
        self.problems.remove(&id);
        self.draw();
        self.read_servers();
        self.read_about(&id);
        self.owner_fallback();
    }

    /// Whether any owner line (dialog or tooltip) is on.
    fn wants_owner(&self) -> bool {
        self.host.boolean("owner") || (self.host.boolean("rail_tooltip") && self.host.boolean("tip_owner"))
    }

    fn ask_owner(&mut self, owner: &str) {
        if !self.wants_owner() {
            return;
        }
        if self.owners.contains_key(owner) || !self.owner_asked.insert(owner.to_owned()) {
            return;
        }
        let tag = format!("owner:{owner}");
        if let Some(answer) = self.host.ask(method::PEOPLE_GET, json!({ "person": owner }), &tag) {
            self.reply(&tag, answer);
        }
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        if tag == "servers" {
            if let HostReturn::Ok(Value::Array(list)) = answer {
                self.servers = list
                    .iter()
                    .filter_map(|s| {
                        Some((
                            discord_id(s["id"].as_str()?).unwrap_or_default().to_owned(),
                            s["name"].as_str()?.to_owned(),
                            s["icon"].as_str().map(str::to_owned),
                        ))
                    })
                    .collect();
                if self.host.boolean("rail_tooltip") {
                    self.queue_all();
                }
                self.draw();
                self.remark();
            }
        } else if let Some(id) = tag.strip_prefix("about:") {
            match answer {
                HostReturn::Ok(_) => {
                    if let Some(about) = about_answer(&answer) {
                        let owner = about.owner.clone();
                        self.problems.remove(id);
                        self.about.insert(id.to_owned(), about);
                        if let Some(owner) = owner {
                            self.ask_owner(&owner);
                        }
                    }
                }
                HostReturn::Denied { reason } | HostReturn::Error { message: reason } => {
                    self.problems.insert(id.to_owned(), reason);
                }
                HostReturn::Unsupported => {
                    self.problems.insert(id.to_owned(), "This Yapfast can't read a server's details yet.".to_owned());
                }
                _ => {}
            }
            self.owner_fallback();
            if self.shown.as_deref() == Some(id) {
                self.draw();
            }
            self.mark(id);
        } else if let Some(owner) = tag.strip_prefix("owner:") {
            if let HostReturn::Ok(found) = answer {
                let name = found["display_name"].as_str().or(found["name"].as_str()).unwrap_or("Unknown user");
                self.owner_known(owner, name);
            } else {
                self.owner_failed.insert(owner.to_owned());
                self.owner_fallback();
            }
        } else if let Some(owner) = tag.strip_prefix("ownerp:") {
            let name = match answer {
                HostReturn::Ok(found) => found["name"].as_str().or(found["username"].as_str()).unwrap_or("Unknown user").to_owned(),
                _ => "Unknown user".to_owned(),
            };
            self.owner_known(owner, &name);
        }
    }

    fn owner_known(&mut self, owner: &str, name: &str) {
        self.owners.insert(owner.to_owned(), name.to_owned());
        self.draw();
        if self.host.boolean("rail_tooltip") && self.host.boolean("tip_owner") {
            let ids: Vec<String> = self.about.iter().filter(|(_, a)| a.owner.as_deref() == Some(owner)).map(|(id, _)| id.clone()).collect();
            for id in ids {
                self.mark(&id);
            }
        }
    }

    /// `people.get` knows only friends and the open member list; for the server the dialog shows,
    /// `people.profile` with the server names the owner once.
    fn owner_fallback(&mut self) {
        if !self.host.boolean("owner") {
            return;
        }
        let Some(owner) = self.shown.as_ref().and_then(|id| self.about.get(id)).and_then(|a| a.owner.clone()) else { return };
        if self.owners.contains_key(&owner) || !self.owner_failed.contains(&owner) || !self.owner_profiled.insert(owner.clone()) {
            return;
        }
        let tag = format!("ownerp:{owner}");
        let server = self.shown.clone().unwrap_or_default();
        if let Some(answer) = self.host.ask(method::PEOPLE_PROFILE, json!({ "person": owner, "server": server }), &tag) {
            self.reply(&tag, answer);
        }
    }

    fn queue_all(&mut self) {
        for (id, _, _) in &self.servers {
            if self.fetched.insert(id.clone()) {
                self.queue.push_back(id.clone());
            }
        }
        self.pump();
    }

    fn pump(&mut self) {
        for _ in 0..PER_TICK {
            let Some(id) = self.queue.pop_front() else { break };
            self.read_about(&id);
        }
        if !self.queue.is_empty() {
            let _ = yapfast_pdk::timers::after(400, "pump");
        }
    }

    /// The server's tooltip on the rail, or nothing when they are off.
    fn mark(&self, id: &str) {
        if !self.host.boolean("rail_tooltip") {
            return;
        }
        let Some(about) = self.about.get(id) else { return };
        let lines = self.lines(about, "tip_", false);
        if lines.is_empty() {
            rail::clear(Spot::Server, id).call();
        } else {
            let text: String = lines.join("\n").chars().take(200).collect();
            PlaceMark::server(id).tooltip(&text).send();
        }
    }

    fn remark(&self) {
        let ids: Vec<String> = self.about.keys().cloned().collect();
        for id in ids {
            self.mark(&id);
        }
    }

    /// `Label: value` lines for the facts the settings (`prefix` + key) turn on.
    fn lines(&self, about: &ServerAbout, prefix: &str, _dialog: bool) -> Vec<String> {
        let on = |key: &str| self.host.boolean(&format!("{prefix}{key}"));
        let mut out = Vec::new();
        if on("owner")
            && let Some(owner) = &about.owner
            && let Some(name) = self.owners.get(owner)
        {
            out.push(format!("Owner: {name}"));
        }
        if on("creation_date") {
            out.push(format!("Created: {}", self.when(about.created_ms)));
        }
        if on("join_date")
            && let Some(joined) = about.joined_ms
        {
            out.push(format!("Joined: {}", self.when(joined)));
        }
        if on("boosts") {
            out.push(format!("Boosts: {}", boosts_line(about)));
        }
        if on("members")
            && let Some(members) = about.member_count
        {
            out.push(format!("Members: {}", grouped(members)));
        }
        if on("channels") {
            out.push(format!("Channels: {}", grouped(u64::from(about.text_channels + about.voice_channels))));
        }
        if on("roles") {
            out.push(format!("Roles: {}", grouped(u64::from(about.role_count))));
        }
        if on("features") {
            let words: Vec<&str> = features(about, kit::now_ms()).into_iter().map(|f| f.0).collect();
            if !words.is_empty() {
                out.push(format!("Features: {}", words.join(", ")));
            }
        }
        out
    }

    fn draw(&self) {
        let Some(id) = &self.shown else { return };
        let mut rows = Vec::new();
        let name = self.name_of(id);
        if self.host.boolean("show_icon") {
            rows.push(ui::row([ui::list_row(&self.icon_of(id), &name, "", false, [])]));
        } else {
            rows.push(ui::row([ui::title(&name)]));
        }
        match (self.about.get(id), self.problems.get(id)) {
            (_, Some(why)) if !self.about.contains_key(id) => rows.push(ui::row([ui::muted(&format!("Couldn't read this server: {why}"))])),
            (None, _) => rows.push(ui::row([ui::spinner("Reading the server")])),
            (Some(about), _) => self.facts(&mut rows, id, about),
        }
        ui::dialog(ui::tree(rows));
    }

    fn facts(&self, rows: &mut Vec<Value>, id: &str, about: &ServerAbout) {
        let _ = id;
        if self.host.boolean("show_banner")
            && let Some(banner) = about.banner.as_deref().and_then(banner_src)
        {
            rows.push(ui::row([ui::image(&banner, "Server banner")]));
        }
        let on = |key: &str| self.host.boolean(key);
        let mut pair = |label: &str, value: Value| rows.push(ui::row([ui::muted(label), value]));
        if on("owner")
            && let Some(owner) = &about.owner
        {
            let shown = match self.owners.get(owner) {
                Some(name) => name.clone(),
                None if self.owner_profiled.contains(owner) || !self.owner_failed.contains(owner) => "Loading".to_owned(),
                None => "Not loaded".to_owned(),
            };
            pair("Server owner", ui::link("owner", &shown));
        }
        if on("creation_date") {
            pair("Created", ui::text(&self.when(about.created_ms)));
        }
        if on("join_date") {
            pair("Joined", ui::text(&about.joined_ms.map(|ms| self.when(ms)).unwrap_or_else(|| "-".to_owned())));
        }
        if on("boosts") {
            pair("Server boosts", ui::text(&boosts_line(about)));
        }
        if on("members") {
            pair("Members", ui::text(&about.member_count.map(grouped).unwrap_or_else(|| "-".to_owned())));
        }
        if on("channels") {
            pair("Channels", ui::text(&channels_line(about)));
        }
        if on("roles") {
            pair("Roles", ui::text(&grouped(u64::from(about.role_count))));
        }
        if on("features") {
            let marks = features(about, kit::now_ms());
            if marks.is_empty() {
                pair("Features", ui::muted("None"));
            } else {
                rows.push(ui::row(marks.into_iter().map(|(words, tone)| ui::badge(words, tone))));
            }
        }
    }
}

/// A server icon's address when it is a picture on Discord's CDN, at 128 px.
pub fn icon_src(address: &str) -> Option<String> {
    cdn(address, 128)
}

/// A banner's address on Discord's CDN, at 1024 px.
pub fn banner_src(address: &str) -> Option<String> {
    cdn(address, 1024)
}

fn cdn(address: &str, size: u32) -> Option<String> {
    let lower = address.to_ascii_lowercase();
    if !(lower.starts_with("https://cdn.discordapp.com/") || lower.starts_with("https://media.discordapp.net/")) || address.len() > 2000 {
        return None;
    }
    let bare = address.split(['?', '#']).next().unwrap_or(address);
    Some(format!("{bare}?size={size}"))
}

fn draw_page() {
    kit::form::show(Some("Server Info opens from a server's menu. Yapfast's own server card already shows the member and channel counts."), SECTIONS);
}

impl Plugin for ServerInfo {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.start();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        self.start();
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            self.draw();
            let known: Vec<String> = self.about.values().filter_map(|a| a.owner.clone()).collect();
            for owner in known {
                self.ask_owner(&owner);
            }
            if self.host.boolean("rail_tooltip") {
                self.read_servers();
                if self.servers.is_empty() {
                    // The list is on its way; its answer queues the reads.
                } else {
                    self.queue_all();
                }
                self.remark();
            } else {
                let _ = rail::clear_list(Spot::Server).call();
            }
        }
        for (tag, answer) in answers.replies {
            self.reply(&tag, answer);
        }
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag == "pump" {
            self.pump();
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        self.start();
        match input {
            Input::Menu { action, target } if action == "info" => self.open(&target),
            Input::Widget { slot, id, .. } if slot == "dialog" && id == "owner" => {
                if let Some(server) = &self.shown
                    && let Some(owner) = self.about.get(server).and_then(|a| a.owner.clone())
                {
                    let _ = ui::open_profile(&owner, Some(server));
                }
            }
            Input::Widget { slot, id, .. } if slot == "settings.page" && id == "#opened" => draw_page(),
            Input::Dismissed { slot } if slot == "dialog" => self.shown = None,
            _ => {}
        }
    }
}

yapfast_plugin!(ServerInfo);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_is_in_a_section() {
        assert!(kit::form::missing(MANIFEST, SECTIONS).is_empty());
    }

    #[test]
    fn dates_in_three_looks() {
        assert_eq!(date(1_709_424_000_000, 0, "dmy", false), "3 Mar 2024");
        assert_eq!(date(1_709_424_000_000, 0, "mdy", false), "Mar 3, 2024");
        assert_eq!(date(1_709_424_000_000, 0, "iso", false), "2024-03-03");
        assert_eq!(date(1_709_424_000_000 + 14 * 3_600_000 + 5 * 60_000, 0, "dmy", true), "3 Mar 2024 14:05");
        assert_eq!(date(1_709_424_000_000, -60, "dmy", false), "2 Mar 2024");
    }

    #[test]
    fn discords_own_look() {
        let at = 1_709_424_000_000; // 3 Mar 2024 00:00 UTC, a Sunday
        let day = 86_400_000;
        assert_eq!(discord_date(at + 14 * 3_600_000 + 5 * 60_000, at + 15 * 3_600_000, 0, true, false), "Today at 2:05 PM");
        assert_eq!(discord_date(at + 14 * 3_600_000 + 5 * 60_000, at + day + 1000, 0, false, false), "Yesterday at 14:05");
        assert_eq!(discord_date(at, at + 3 * day, 0, true, false), "Last Sunday at 12:00 AM");
        assert_eq!(discord_date(at, at + 30 * day, 0, true, false), "03/03/2024");
        assert_eq!(discord_date(at, at + 30 * day, 0, false, true), "03/03/2024 00:00");
    }

    #[test]
    fn numbers_group_by_thousands() {
        assert_eq!(grouped(0), "0");
        assert_eq!(grouped(999), "999");
        assert_eq!(grouped(1_234_567), "1,234,567");
    }

    #[test]
    fn only_discord_pictures_draw() {
        assert_eq!(icon_src("https://cdn.discordapp.com/icons/1/a.png").as_deref(), Some("https://cdn.discordapp.com/icons/1/a.png?size=128"));
        assert_eq!(icon_src("https://evil.example/a.png"), None);
    }
}
