//! Last Message Date: when someone last wrote in this server or DM, on their
//! profile.
//!
//! Re-implemented from the behaviour of BetterDiscord's LastMessageDate by
//! DevilBro (GPL-3.0); no code of it is used. The original adds a section to
//! the user popout and the profile modal and asks Discord's message search
//! for the newest message of that author, in the server (or in the DM), then
//! follows MESSAGE_CREATE and MESSAGE_DELETE to keep the answer right. Here
//! `profile_open` starts one `messages.search` (`from:<person>`, newest
//! first) and the section is drawn for that person with `profile.section`.
//! Discord's search rate limit is the account's, so a lookup is made once per
//! person and place, kept, and asked one at a time.

use std::collections::{HashMap, VecDeque};

use kit::scope::{self, Picker};
use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::event::MessageView;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// Lookups kept, the oldest dropped first.
const KEPT: usize = 200;

/// The bare id inside a Yapfast id such as `discord:123`.
fn bare(id: &str) -> &str {
    kit::text::discord_id(id).unwrap_or_else(|| id.rsplit(':').next().unwrap_or(id))
}

/// A civil date and time of day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Civil {
    pub year: i64,
    pub month: u32,
    pub day: u32,
    /// 0 is Sunday.
    pub weekday: u32,
    pub hour: u32,
    pub minute: u32,
}

/// The date and time of Unix milliseconds shifted by `offset_minutes`.
pub fn civil(ms: u64, offset_minutes: i64) -> Civil {
    let seconds = ms as i64 / 1000 + offset_minutes * 60;
    let days = seconds.div_euclid(86_400);
    let rest = seconds.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    Civil {
        year: yoe + era * 400 + i64::from(month <= 2),
        month,
        day,
        weekday: (days + 4).rem_euclid(7) as u32,
        hour: (rest / 3600) as u32,
        minute: (rest % 3600 / 60) as u32,
    }
}

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

/// How the date is written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Style {
    pub date: String,
    pub weekday: bool,
    /// `off`, `h24` or `h12`.
    pub time: String,
    /// `off`, `after` or `only`.
    pub relative: String,
    pub offset_minutes: i64,
}

impl Default for Style {
    fn default() -> Self {
        Style { date: "mdy_mon".into(), weekday: false, time: "off".into(), relative: "off".into(), offset_minutes: 0 }
    }
}

/// The date alone, as the style writes it.
pub fn date_text(at: u64, style: &Style) -> String {
    let c = civil(at, style.offset_minutes);
    let month = MONTHS[(c.month - 1) as usize];
    let mut text = match style.date.as_str() {
        "dmy_mon" => format!("{} {} {}", c.day, &month[..3], c.year),
        "dmy_long" => format!("{} {month} {}", c.day, c.year),
        "mdy_long" => format!("{month} {}, {}", c.day, c.year),
        "dmy_dot" => format!("{:02}.{:02}.{}", c.day, c.month, c.year),
        "dmy_slash" => format!("{:02}/{:02}/{}", c.day, c.month, c.year),
        "mdy_slash" => format!("{:02}/{:02}/{}", c.month, c.day, c.year),
        "iso" => format!("{}-{:02}-{:02}", c.year, c.month, c.day),
        _ => format!("{} {}, {}", &month[..3], c.day, c.year),
    };
    if style.weekday {
        text = format!("{}, {text}", &DAYS[c.weekday as usize][..3]);
    }
    match style.time.as_str() {
        "h24" => text.push_str(&format!(", {:02}:{:02}", c.hour, c.minute)),
        "h12" => {
            let hour = if c.hour % 12 == 0 { 12 } else { c.hour % 12 };
            text.push_str(&format!(", {hour}:{:02} {}", c.minute, if c.hour < 12 { "AM" } else { "PM" }));
        }
        _ => {}
    }
    text
}

/// The exact date and time, for the tooltip.
pub fn exact_text(at: u64, offset_minutes: i64) -> String {
    let c = civil(at, offset_minutes);
    format!("{}, {} {} {}, {:02}:{:02}", DAYS[c.weekday as usize], c.day, MONTHS[(c.month - 1) as usize], c.year, c.hour, c.minute)
}

/// How long before `now`: "5 minutes ago".
pub fn ago(at: u64, now: u64) -> String {
    let seconds = now.saturating_sub(at) / 1000;
    let (count, unit) = match seconds {
        0..=59 => return "just now".to_owned(),
        60..=3599 => (seconds / 60, "minute"),
        3600..=86_399 => (seconds / 3600, "hour"),
        86_400..=2_591_999 => (seconds / 86_400, "day"),
        2_592_000..=31_535_999 => (seconds / 2_592_000, "month"),
        _ => (seconds / 31_536_000, "year"),
    };
    format!("{count} {unit}{} ago", if count == 1 { "" } else { "s" })
}

/// What the line says for a message at `at`.
pub fn line_text(at: u64, now: u64, style: &Style) -> String {
    match style.relative.as_str() {
        "only" if now > 0 => ago(at, now),
        "after" if now > 0 => format!("{} ({})", date_text(at, style), ago(at, now)),
        _ => date_text(at, style),
    }
}

/// The last message found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Last {
    pub room: String,
    pub message: String,
    pub at: u64,
    pub body: String,
}

/// What a lookup found: a message, or none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    Message(Last),
    Nothing,
}

/// What a person's section shows.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Shown {
    /// Not asked yet: a button.
    Idle,
    Loading,
    Done(Found),
    Failed(String),
    /// Discord is still indexing and found nothing yet.
    Indexing,
}

#[derive(Clone, Debug)]
struct Look {
    place: String,
    shown: Shown,
}

#[derive(Clone, Debug)]
struct Kept {
    checked: u64,
    found: Found,
}

/// The pieces of the section that don't change with the plugin's state.
#[derive(Clone, Debug, Default)]
pub struct Options {
    pub title: String,
    pub style: Style,
    pub channel: bool,
    pub snippet: bool,
    pub snippet_length: usize,
}

/// The rows of a finished section: the title, the date (a press opens the
/// message; its tooltip names the channel and the exact time), and the
/// optional channel and snippet lines.
pub fn found_rows(found: &Found, options: &Options, now: u64, room_name: Option<&str>) -> Vec<Value> {
    let mut rows = vec![ui::row([ui::heading(&options.title)])];
    match found {
        Found::Nothing => rows.push(ui::row([ui::tip(ui::icon_muted("calendar", "---"), "They have no message here that Discord's search found")])),
        Found::Message(last) => {
            let place = room_name.unwrap_or_default();
            let tip = if place.is_empty() { exact_text(last.at, options.style.offset_minutes) } else { format!("{place}, {}", exact_text(last.at, options.style.offset_minutes)) };
            rows.push(ui::row([
                ui::glyph("calendar", "normal"),
                ui::tip(ui::link("open", &line_text(last.at, now, &options.style)), &format!("{tip}. Press to show the message")),
                ui::at_end(ui::small(ui::tip(ui::icon_button("refresh", "refresh", "Look up again"), "Ask Discord again"))),
            ]));
            if options.channel && !place.is_empty() {
                rows.push(ui::row([ui::icon_muted(if place.starts_with('#') { "hash" } else { "message" }, place.trim_start_matches('#'))]));
            }
            if options.snippet && !last.body.trim().is_empty() {
                let one_line = last.body.split_whitespace().collect::<Vec<_>>().join(" ");
                rows.push(ui::row([ui::muted(&ui::clip(&one_line, options.snippet_length.max(1)))]));
            }
        }
    }
    rows
}

/// The newest hit by `person`, from a `messages.search` answer; `None` when
/// the page holds none.
pub fn newest(page: &Value, person: &str) -> Option<Last> {
    page["hits"].as_array()?.iter().find(|hit| hit["author"].as_str().is_none_or(|author| bare(author) == bare(person))).map(|hit| Last {
        room: hit["room"].as_str().unwrap_or_default().to_owned(),
        message: hit["message"].as_str().unwrap_or_default().to_owned(),
        at: hit["at"].as_u64().unwrap_or(0),
        body: hit["body"].as_str().unwrap_or_default().to_owned(),
    })
}

#[derive(Default)]
struct LastMessageDate {
    host: Host,
    picker: Picker,
    started: bool,
    offset_minutes: i64,
    kept: HashMap<String, Kept>,
    order: VecDeque<String>,
    looks: HashMap<String, Look>,
    look_order: VecDeque<String>,
    /// People still to ask about, one at a time.
    queue: VecDeque<String>,
    asking: Option<String>,
    room_names: HashMap<String, String>,
}

/// Discord's raw text (`<@id>`, `<:name:id>`, `<t:..>`) as words, for the snippet.
pub fn readable(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('<') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let Some(close) = after.find('>').filter(|close| *close <= 64) else {
            out.push('<');
            rest = after;
            continue;
        };
        let inside = &after[..close];
        let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        let replaced = if inside.strip_prefix("@&").is_some_and(digits) {
            Some("@role".to_owned())
        } else if inside.strip_prefix('@').map(|id| id.strip_prefix('!').unwrap_or(id)).is_some_and(digits) {
            Some("@user".to_owned())
        } else if inside.strip_prefix('#').is_some_and(digits) {
            Some("#channel".to_owned())
        } else if let Some(emoji) = inside.strip_prefix("a:").or_else(|| inside.strip_prefix(':')) {
            emoji.split_once(':').filter(|(name, id)| !name.is_empty() && digits(id)).map(|(name, _)| format!(":{name}:"))
        } else if inside.strip_prefix("t:").and_then(|s| s.split(':').next()).is_some_and(digits) {
            Some("a time".to_owned())
        } else {
            None
        };
        match replaced {
            Some(words) => out.push_str(&words),
            None => {
                out.push('<');
                out.push_str(inside);
                out.push('>');
            }
        }
        rest = &after[close + 1..];
    }
    out.push_str(rest);
    out
}

fn key(place: &str, person: &str) -> String {
    format!("{place}|{}", bare(person))
}

impl LastMessageDate {
    fn start(&mut self) {
        if self.started {
            return;
        }
        self.started = true;
        self.host.load(MANIFEST);
        self.host.read_all();
        self.picker.load(&self.host);
        if let Some(HostReturn::Ok(locale)) = self.host.ask(method::APP_LOCALE, json!({}), "locale") {
            self.offset_minutes = locale["utc_offset_minutes"].as_i64().unwrap_or(0);
        }
        self.picker.refresh(&mut self.host);
        self.page();
    }

    fn options(&self) -> Options {
        let title = self.host.string("title");
        Options {
            title: if title.trim().is_empty() { "Last sent Message".into() } else { title },
            style: Style {
                date: self.host.string("date_format"),
                weekday: self.host.boolean("weekday"),
                time: self.host.string("time"),
                relative: self.host.string("relative"),
                offset_minutes: self.offset_minutes,
            },
            channel: self.host.boolean("channel"),
            snippet: self.host.boolean("snippet"),
            snippet_length: self.host.integer("snippet_length").clamp(10, 300) as usize,
        }
    }

    fn page(&self) {
        let mut rows = vec![
            ui::row([ui::muted("Asks Discord's message search for the newest message of the person whose profile opens, in that server or in the DM. Discord limits how often an account may search, so a lookup is made when you open a full profile, kept, and asked one at a time. Messages in age-restricted channels may not be found.")]),
        ];
        rows.extend(kit::form::sections(&[
            ("Where it shows", &["full", "card"]),
            ("The date", &["title", "date_format", "weekday", "time", "relative"]),
            ("Under the date", &["channel", "snippet", "snippet_length"]),
            ("Lookups", &["keep", "live"]),
        ]));
        rows.push(ui::row([ui::caption("Servers and DMs")]));
        rows.extend(self.picker.rows("Where a profile may be looked up. A server counts for all its channels."));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn keep_ms(&self) -> Option<u64> {
        match self.host.string("keep").parse::<u64>().unwrap_or(30) {
            0 => None,
            minutes => Some(minutes * 60_000),
        }
    }

    fn fresh(&self, key: &str) -> Option<&Found> {
        let kept = self.kept.get(key)?;
        let now = kit::now_ms();
        match self.keep_ms() {
            Some(span) if now > 0 && now.saturating_sub(kept.checked) > span => None,
            _ => Some(&kept.found),
        }
    }

    fn remember(&mut self, key: &str, found: Found) {
        self.kept.insert(key.to_owned(), Kept { checked: kit::now_ms(), found });
        self.order.retain(|old| old != key);
        self.order.push_back(key.to_owned());
        while self.order.len() > KEPT {
            if let Some(old) = self.order.pop_front() {
                self.kept.remove(&old);
            }
        }
    }

    /// The place to search for a profile opened in `server`: the server, or the
    /// open DM. `None` when there is neither (a card in a channel is always in a server).
    fn place_for(&mut self, server: Option<&str>) -> Option<String> {
        if let Some(server) = server {
            return Some(kit::text::server_id(server).to_owned());
        }
        match self.host.ask(method::ROOMS_SELECTED, json!({}), "selected")? {
            HostReturn::Ok(room) if room["dm"].as_bool().unwrap_or(false) => room["id"].as_str().map(str::to_owned),
            _ => None,
        }
    }

    fn covered(&self, place: &str) -> bool {
        // A server is matched through any room of it.
        let room = if kit::text::room_parts(place).is_some() { place.to_owned() } else { format!("discord:{}:0", bare(place)) };
        self.picker.scope.covers(&room)
    }

    fn opened(&mut self, opened: &kit::ProfileOpen) {
        let large = opened.large || opened.beside_dm;
        let mode = if large {
            if self.host.boolean("full") { "auto" } else { "off" }
        } else {
            match self.host.string("card").as_str() {
                "off" => "off",
                "auto" => "auto",
                _ => "button",
            }
        };
        let person = opened.person.clone();
        let place = if mode == "off" { None } else { self.place_for(opened.server.as_deref()) };
        let Some(place) = place.filter(|place| self.covered(place)) else {
            self.looks.remove(&person);
            self.look_order.retain(|old| *old != person);
            ui::clear_slot_for("profile.section", &person);
            return;
        };
        let key = key(&place, &person);
        let shown = match self.fresh(&key) {
            Some(found) => Shown::Done(found.clone()),
            None if mode == "auto" => Shown::Loading,
            None => Shown::Idle,
        };
        let wants = shown == Shown::Loading;
        self.looks.insert(person.clone(), Look { place, shown });
        self.look_order.retain(|old| *old != person);
        self.look_order.push_back(person.clone());
        while self.look_order.len() > KEPT {
            if let Some(old) = self.look_order.pop_front() {
                self.looks.remove(&old);
                ui::clear_slot_for("profile.section", &old);
            }
        }
        self.draw(&person);
        if wants {
            self.enqueue(&person);
        }
    }

    fn enqueue(&mut self, person: &str) {
        if let Some(look) = self.looks.get_mut(person) {
            look.shown = Shown::Loading;
        }
        if self.asking.as_deref() != Some(person) && !self.queue.iter().any(|queued| queued == person) {
            self.queue.push_back(person.to_owned());
        }
        self.draw(person);
        self.next();
    }

    /// Asks about the next person, when none is being asked about.
    fn next(&mut self) {
        while self.asking.is_none() {
            let Some(person) = self.queue.pop_front() else { return };
            let Some(look) = self.looks.get(&person).cloned() else { continue };
            self.asking = Some(person.clone());
            let tag = format!("search:{person}");
            let payload = json!({ "place": look.place, "query": format!("from:{}", bare(&person)), "offset": 0 });
            if let Some(answer) = self.host.ask(method::MESSAGES_SEARCH, payload, &tag) {
                self.reply(&tag, answer);
            }
        }
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        if let Some(room) = tag.strip_prefix("room:") {
            if let HostReturn::Ok(found) = &answer
                && let Some(name) = found["name"].as_str()
            {
                let named = if found["dm"].as_bool().unwrap_or(false) { "Direct Messages".to_owned() } else { format!("#{name}") };
                self.room_names.insert(room.to_owned(), named);
                let people: Vec<String> = self.looks.iter().filter(|(_, look)| matches!(&look.shown, Shown::Done(Found::Message(last)) if last.room == room)).map(|(person, _)| person.clone()).collect();
                for person in people {
                    self.draw(&person);
                }
            }
            return;
        }
        if tag == scope::SERVERS_TAG {
            if self.picker.servers_answered(&answer) {
                self.page();
            }
            return;
        }
        let Some(person) = tag.strip_prefix("search:") else { return };
        let person = person.to_owned();
        if self.asking.as_deref() == Some(person.as_str()) {
            self.asking = None;
        }
        let place = self.looks.get(&person).map(|look| look.place.clone());
        let shown = match answer {
            HostReturn::Ok(page) => match newest(&page, &person) {
                Some(last) => Shown::Done(Found::Message(last)),
                None if page["indexing"].as_bool().unwrap_or(false) => Shown::Indexing,
                None => Shown::Done(Found::Nothing),
            },
            HostReturn::Unsupported => Shown::Failed("This Yapfast can't search messages for plugins.".into()),
            HostReturn::Denied { reason } => Shown::Failed(reason),
            HostReturn::Error { message } => Shown::Failed(message),
            other => Shown::Failed(format!("{other:?}")),
        };
        if let (Some(place), Shown::Done(found)) = (&place, &shown) {
            self.remember(&key(place, &person), found.clone());
            if let Found::Message(last) = found
                && !self.room_names.contains_key(&last.room)
                && let Some(answer) = self.host.ask(method::ROOMS_GET, json!({ "room": last.room }), &format!("room:{}", last.room))
            {
                self.reply(&format!("room:{}", last.room), answer);
            }
        }
        if let Some(look) = self.looks.get_mut(&person) {
            look.shown = shown;
        }
        self.draw(&person);
        self.next();
    }

    fn draw(&self, person: &str) {
        let Some(look) = self.looks.get(person) else { return };
        let options = self.options();
        let head = ui::row([ui::heading(&options.title)]);
        let tree = match &look.shown {
            Shown::Idle => ui::tree([
                head,
                ui::row([ui::tip(ui::small(ui::secondary("look", "Look up")), "Asks Discord's search for their newest message here. Discord limits how often an account may search")]),
            ]),
            Shown::Loading => ui::tree([head, ui::row([ui::spinner("Looking up their last message")])]),
            Shown::Indexing => ui::tree([head, ui::row([ui::muted("Discord is still indexing this place"), ui::at_end(ui::small(ui::secondary("look", "Try again")))])]),
            Shown::Failed(why) => ui::tree([head, ui::row([ui::tip(ui::muted("Couldn't be looked up"), why), ui::at_end(ui::small(ui::secondary("look", "Try again")))])]),
            Shown::Done(found) => {
                let name = match found {
                    Found::Message(last) => self.room_names.get(&last.room).map(String::as_str),
                    Found::Nothing => None,
                };
                ui::tree(found_rows(found, &options, kit::now_ms(), name))
            }
        };
        ui::set_slot_for("profile.section", person, tree);
    }

    fn redraw_all(&self) {
        for person in self.looks.keys() {
            self.draw(person);
        }
    }

    /// A message arrived or went: keep the kept dates right.
    fn follow(&mut self, event: &Event) {
        if self.kept.is_empty() || !self.host.boolean("live") {
            return;
        }
        match event {
            Event::MessageCreate(_) => {
                let Some(message) = event.message() else { return };
                self.arrived(message);
            }
            Event::MessageDelete(_) => {
                let id = event.payload()["id"].as_str().unwrap_or_default().to_owned();
                let gone: Vec<String> = self.kept.iter().filter(|(_, kept)| matches!(&kept.found, Found::Message(last) if last.message == id)).map(|(key, _)| key.clone()).collect();
                for key in gone {
                    self.kept.remove(&key);
                    self.order.retain(|old| *old != key);
                    let people: Vec<String> = self.looks.iter().filter(|(person, look)| self::key(&look.place, person) == key).map(|(person, _)| person.clone()).collect();
                    for person in people {
                        if let Some(look) = self.looks.get_mut(&person) {
                            look.shown = Shown::Idle;
                        }
                        self.draw(&person);
                    }
                }
            }
            _ => {}
        }
    }

    fn arrived(&mut self, message: MessageView) {
        let author = bare(&message.author.id).to_owned();
        let server = kit::text::room_parts(&message.room).map(|(server, _)| server.to_owned());
        let places: Vec<String> = self
            .kept
            .keys()
            .filter_map(|key| key.rsplit_once('|'))
            .filter(|(place, person)| {
                *person == author
                    && (*place == message.room || server.as_deref().is_some_and(|server| server != "@me" && bare(place) == server))
            })
            .map(|(place, _)| place.to_owned())
            .collect();
        for place in places {
            let last = Last { room: message.room.clone(), message: message.id.clone(), at: message.at, body: readable(&message.body) };
            self.remember(&key(&place, &author), Found::Message(last.clone()));
            let people: Vec<String> = self.looks.iter().filter(|(person, look)| look.place == place && bare(person) == author).map(|(person, _)| person.clone()).collect();
            for person in people {
                if let Some(look) = self.looks.get_mut(&person) {
                    look.shown = Shown::Done(Found::Message(last.clone()));
                }
                self.draw(&person);
            }
        }
    }

    fn open(&self, person: &str) {
        if let Some(Look { shown: Shown::Done(Found::Message(last)), .. }) = self.looks.get(person) {
            match yapfast_pdk::call::send(method::MESSAGES_JUMP_TO, json!({ "room": last.room, "message": last.message })) {
                Ok(HostReturn::Denied { reason } | HostReturn::Error { message: reason }) => ui::toast(&format!("Couldn't open the message: {reason}")),
                _ => {}
            }
        }
    }
}

impl Plugin for LastMessageDate {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.start();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        self.start();
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            self.page();
            self.redraw_all();
        }
        for (tag, answer) in answers.replies {
            self.reply(&tag, answer);
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        self.start();
        if let Some(opened) = kit::ProfileOpen::of(&event) {
            self.opened(&opened);
        } else {
            self.follow(&event);
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        self.start();
        match input {
            Input::Widget { slot, id, subject, value } if slot == "profile.section" => match id.as_str() {
                "look" | "refresh" => {
                    if self.looks.contains_key(&subject) {
                        self.enqueue(&subject);
                    }
                }
                "open" => self.open(&subject),
                _ => {
                    let _ = value;
                }
            },
            Input::Widget { slot, id, value, .. } if slot == "settings.page" => {
                if id == "#opened" {
                    self.picker.refresh(&mut self.host);
                    self.page();
                } else if self.picker.input(&mut self.host, &id, &value) || self.picker.take_redraw() {
                    self.page();
                }
            }
            _ => {}
        }
    }
}

yapfast_plugin!(LastMessageDate);

#[cfg(test)]
mod tests {
    use super::*;

    fn style() -> Style {
        Style::default()
    }

    // 2024-03-13 14:05:00 UTC, a Wednesday.
    const AT: u64 = 1_710_338_700_000;

    #[test]
    fn dates() {
        assert_eq!(date_text(AT, &style()), "Mar 13, 2024");
        let of = |date: &str| date_text(AT, &Style { date: date.into(), ..style() });
        assert_eq!(of("dmy_mon"), "13 Mar 2024");
        assert_eq!(of("dmy_long"), "13 March 2024");
        assert_eq!(of("mdy_long"), "March 13, 2024");
        assert_eq!(of("dmy_dot"), "13.03.2024");
        assert_eq!(of("dmy_slash"), "13/03/2024");
        assert_eq!(of("mdy_slash"), "03/13/2024");
        assert_eq!(of("iso"), "2024-03-13");
        assert_eq!(date_text(AT, &Style { weekday: true, ..style() }), "Wed, Mar 13, 2024");
        assert_eq!(date_text(AT, &Style { time: "h24".into(), ..style() }), "Mar 13, 2024, 14:05");
        assert_eq!(date_text(AT, &Style { time: "h12".into(), ..style() }), "Mar 13, 2024, 2:05 PM");
        assert_eq!(date_text(AT + 10 * 3_600_000, &Style { time: "h12".into(), ..style() }), "Mar 14, 2024, 12:05 AM");
        assert_eq!(date_text(AT, &Style { offset_minutes: -15 * 60, ..style() }), "Mar 12, 2024");
        assert_eq!(exact_text(AT, 0), "Wednesday, 13 March 2024, 14:05");
    }

    #[test]
    fn how_long_ago() {
        assert_eq!(ago(AT, AT + 5_000), "just now");
        assert_eq!(ago(AT, AT + 60_000), "1 minute ago");
        assert_eq!(ago(AT, AT + 3 * 3_600_000), "3 hours ago");
        assert_eq!(ago(AT, AT + 4 * 86_400_000), "4 days ago");
        assert_eq!(ago(AT, AT + 70 * 86_400_000), "2 months ago");
        assert_eq!(ago(AT, AT + 800 * 86_400_000), "2 years ago");
        let after = Style { relative: "after".into(), ..style() };
        assert_eq!(line_text(AT, AT + 86_400_000, &after), "Mar 13, 2024 (1 day ago)");
        let only = Style { relative: "only".into(), ..style() };
        assert_eq!(line_text(AT, AT + 86_400_000, &only), "1 day ago");
        assert_eq!(line_text(AT, 0, &only), "Mar 13, 2024", "no clock: the date");
    }

    #[test]
    fn the_newest_hit_of_that_person() {
        let page = json!({ "total": 2, "hits": [
            { "room": "discord:1:2", "message": "d:9", "author": "discord:175928847299117063", "body": "hi", "at": 5 },
            { "room": "discord:1:2", "message": "d:8", "author": "discord:175928847299117063", "body": "old", "at": 4 }] });
        assert_eq!(newest(&page, "discord:175928847299117063").map(|last| last.message), Some("d:9".into()));
        assert!(newest(&page, "discord:999928847299117063").is_none());
        assert!(newest(&json!({ "total": 0, "hits": [] }), "x").is_none());
    }

    #[test]
    fn rows_follow_the_options() {
        let last = Found::Message(Last { room: "r".into(), message: "m".into(), at: AT, body: "hello   there\nfriend".into() });
        let plain = Options { title: "Last sent Message".into(), snippet_length: 80, ..Options::default() };
        let text = |rows: &[Value]| yapfast_pdk::json::to_string(rows).unwrap();
        let base = text(&found_rows(&last, &plain, 0, Some("#general")));
        assert!(base.contains("Last sent Message") && base.contains("Mar 13, 2024") && base.contains("#general") && !base.contains("hello"), "{base}");
        let rich = Options { channel: true, snippet: true, snippet_length: 8, ..plain.clone() };
        let more = text(&found_rows(&last, &rich, 0, Some("#general")));
        assert!(more.contains("\"hash\"") && more.contains("hello t"), "{more}");
        assert!(text(&found_rows(&Found::Nothing, &plain, 0, None)).contains("---"));
        assert!(kit::form::missing(MANIFEST, &[("", &["full", "card", "title", "date_format", "weekday", "time", "relative", "channel", "snippet", "snippet_length", "keep", "live"])]).is_empty());
    }
}
