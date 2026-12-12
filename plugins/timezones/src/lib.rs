//! Timezones: people's local time, beside their name on their messages and on
//! their profile.
//!
//! Re-implemented from the behaviour of Equicord's Timezones (GPL-3.0); no code
//! of it is used. Time zones are kept per person on this computer, set from a
//! person's menu or the plugin's page with a picker, and can also be read from
//! the public list at timezone.creations.works that the original reads. A
//! WebAssembly plugin has no time zone database, so `zones.rs` carries every
//! IANA zone with the rule it follows now and `tz.rs` works the rules out.

mod tz;
mod zones;

use std::collections::{BTreeMap, HashMap};

use kit::{AuthorBadge, Decorate, DecorateRequest, Decoration, Host, ui};
use serde::{Deserialize, Serialize};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::http::{HttpRequest, HttpResponse};
use yapfast_pdk::json::{self, Value, json};
use yapfast_pdk::prelude::*;

pub use tz::Style;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const DATABASE: &str = "https://timezone.creations.works/list";
/// How many minutes the profile's clock keeps ticking after the last click.
const TICKS: u32 = 60;

/// A time zone saved on this computer for one person.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saved {
    pub zone: String,
    #[serde(default)]
    pub name: String,
}

/// The bare Discord id of a person, whatever Yapfast wrapped it in.
pub fn bare(person: &str) -> String {
    kit::text::person_id(person).to_owned()
}

/// What an older Yapfast called the signed-in account: its zone was saved under
/// this word, before the host sent the account's real id.
const OLD_ACCOUNT_KEY: &str = "Discord";

/// When a Discord message was sent, from its id, in Unix milliseconds.
pub fn sent_at(message: &str) -> Option<u64> {
    yapfast_pdk::discord::snowflake_ms(message)
}

/// The database's answer, `{ "<id>": { "timezone": "Europe/London", … } }`,
/// as zone indexes by id; entries without a zone this table knows are left out.
pub fn read_database(body: &str) -> Result<HashMap<u64, u16>, String> {
    #[derive(Deserialize)]
    struct Entry {
        #[serde(default)]
        timezone: Option<String>,
    }
    let entries: HashMap<String, Entry> = json::from_str(body).map_err(|error| format!("its list made no sense: {error}"))?;
    Ok(entries
        .into_iter()
        .filter_map(|(id, entry)| Some((id.parse().ok()?, tz::find(entry.timezone.as_deref()?)? as u16)))
        .collect())
}

/// The database as the plugin stores it: `id:zone,id:zone`.
pub fn pack(database: &HashMap<u64, u16>) -> String {
    let mut out = String::with_capacity(database.len() * 24);
    for (id, zone) in database {
        if !out.is_empty() {
            out.push(',');
        }
        out.push_str(&format!("{id}:{zone}"));
    }
    out
}

pub fn unpack(text: &str) -> HashMap<u64, u16> {
    text.split(',')
        .filter_map(|pair| {
            let (id, zone) = pair.split_once(':')?;
            let zone: u16 = zone.parse().ok()?;
            (usize::from(zone) < zones::ZONES.len()).then_some(())?;
            Some((id.parse().ok()?, zone))
        })
        .collect()
}

/// What the plugin shows for one zone at one moment: the short line and the
/// long one for its tooltip.
#[derive(Clone, Copy, Debug, Default)]
pub struct Look {
    pub style: Style,
    /// Show the zone's short name beside the time.
    pub info: bool,
    /// Name the zone even when it is this computer's own.
    pub name_local: bool,
}

/// `14:03 CET`, `14:03`, or `local` for someone in this computer's zone, and
/// the tooltip's `Tuesday 3 March 2026, 14:03 (Europe/Berlin)`.
pub fn describe(zone: usize, at_ms: u64, look: Look, system: Option<&str>) -> (String, String) {
    let utc = (at_ms / 1000) as i64;
    let local = tz::at(zone, utc);
    let shifted = utc + i64::from(local.offset);
    let time = tz::clock(shifted, look.style);
    let name = tz::name(zone);
    let is_local = look.info && !look.name_local && system == Some(name);
    let short = if !look.info {
        time
    } else if is_local {
        "local".to_owned()
    } else {
        format!("{time} {}", local.short)
    };
    let long = tz::long(shifted, look.style);
    // The original's tooltip: the long time, and whether it's yours.
    let tip = if is_local { format!("{long} (Your local timezone)") } else { long };
    (short, tip)
}

/// The most options the picker's drop-down takes.
const OPTIONS: usize = 64;

/// The time zone picker's state.
#[derive(Clone, Debug, Default)]
struct Picker {
    person: String,
    name: String,
    region: usize,
    chosen: Option<usize>,
    search: String,
}

#[derive(Default)]
struct Timezones {
    host: Host,
    started: bool,
    saved: BTreeMap<String, Saved>,
    database: HashMap<u64, u16>,
    database_at: u64,
    database_state: String,
    me: String,
    system_zone: Option<String>,
    /// In a DM, the other person, as their messages showed them.
    dm_other: HashMap<String, String>,
    /// The people whose profiles opened lately (the section is drawn for each,
    /// the newest last) and how many ticks are left.
    shown: Vec<(String, String)>,
    ticks: u32,
    picker: Option<Picker>,
    regions: Vec<tz::Region>,
    friends: Vec<(String, String)>,
    /// Friends' avatars by id, from the same list.
    avatars: HashMap<String, String>,
    page_friend: String,
    /// The page's Refresh Database Timezones was pressed: its answer says how it went.
    refresh_asked: bool,
    names: HashMap<String, String>,
}

impl Timezones {
    fn look(&self) -> Look {
        Look {
            style: Style {
                twenty_four: self.host.boolean("twenty_four"),
                seconds: self.host.boolean("seconds"),
            },
            info: self.host.boolean("show_info"),
            name_local: self.host.boolean("show_local_name"),
        }
    }

    /// A person's zone: the database's or the one saved here, as the
    /// settings prefer.
    fn zone_of(&self, person: &str) -> Option<usize> {
        let person = bare(person);
        let saved = self.saved.get(&person).and_then(|saved| tz::find(&saved.zone));
        let from_database = || {
            if !self.host.boolean("use_database") {
                return None;
            }
            let id: u64 = person.parse().ok()?;
            self.database.get(&id).map(|zone| usize::from(*zone))
        };
        if self.host.boolean("prefer_database") {
            from_database().or(saved)
        } else {
            saved.or_else(from_database)
        }
    }

    fn name_of(&self, person: &str) -> String {
        let person = bare(person);
        if let Some(name) = self.names.get(&person) {
            return name.clone();
        }
        if let Some(saved) = self.saved.get(&person).filter(|saved| !saved.name.is_empty()) {
            return saved.name.clone();
        }
        if let Some((_, name)) = self.friends.iter().find(|(id, _)| bare(id) == person) {
            return name.clone();
        }
        "this person".to_owned()
    }

    /// Learns a person's name from Yapfast, when it knows them.
    fn learn_name(&mut self, person: &str) {
        let key = bare(person);
        if self.names.contains_key(&key) {
            return;
        }
        if let Some(HostReturn::Ok(found)) = self.host.ask(method::PEOPLE_GET, json!({ "person": person }), "name")
            && let Some(name) = found["display_name"].as_str().or(found["name"].as_str())
        {
            self.names.insert(key, name.to_owned());
        }
    }

    fn start(&mut self) {
        if self.started {
            return;
        }
        self.started = true;
        self.host.load(MANIFEST);
        self.host.read_all();
        self.saved = self.host.get("zones").unwrap_or_default();
        if let Some(HostReturn::Ok(me)) = self.host.ask(method::ACCOUNT_ME, json!({}), "me") {
            self.me = bare(me["id"].as_str().unwrap_or_default());
        }
        self.move_old_own_zone();
        if let Some(HostReturn::Ok(locale)) = self.host.ask(method::APP_LOCALE, json!({}), "locale") {
            self.system_zone = locale["time_zone"].as_str().filter(|zone| tz::find(zone).is_some()).map(str::to_owned);
        }
        self.regions = tz::regions();
        self.load_database();
        self.draw_section();
        self.draw_page();
    }

    /// A zone saved for yourself before the host sent the account's real id sits
    /// under "Discord": moved once to your id (one already saved there wins).
    fn move_old_own_zone(&mut self) {
        if self.me.is_empty() || self.me == OLD_ACCOUNT_KEY || !yapfast_pdk::discord::is_snowflake(&self.me) {
            return;
        }
        let Some(old) = self.saved.remove(OLD_ACCOUNT_KEY) else { return };
        self.saved.entry(self.me.clone()).or_insert(old);
        self.host.put("zones", &self.saved);
    }

    fn load_database(&mut self) {
        if !self.host.boolean("use_database") {
            self.database_state = "Off.".to_owned();
            return;
        }
        let kept: Option<Value> = self.host.get("database");
        if let Some(kept) = kept
            && kept["table"].as_u64() == Some(zones::ZONES.len() as u64)
        {
            self.database = unpack(kept["data"].as_str().unwrap_or_default());
            self.database_at = kept["at"].as_u64().unwrap_or(0);
        }
        let hours = self.host.integer("database_hours").max(1) as u64;
        let now = kit::now_ms();
        if self.database.is_empty() || now.saturating_sub(self.database_at) > hours * 3_600_000 {
            self.fetch_database();
        } else {
            self.database_state = format!("{} time zones, read {}.", people_s(self.database.len()), ago(now, self.database_at));
        }
    }

    fn fetch_database(&mut self) {
        self.database_state = "Reading the list…".to_owned();
        // Equicord's Database URL names the server; its list lives at /list.
        let chosen = self.host.string("database_url");
        let base = chosen.trim().trim_end_matches('/');
        let url = if !base.starts_with("https://") {
            DATABASE.to_owned()
        } else if base.ends_with("/list") {
            base.to_owned()
        } else {
            format!("{base}/list")
        };
        let request = HttpRequest::get(&url).with_header("Accept", "application/json");
        if let Some(answer) = self.host.ask(method::HTTP_FETCH, request, "database") {
            self.reply("database", answer);
        }
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        match tag {
            "database" => {
                let outcome = match answer {
                    HostReturn::Ok(value) => match json::from_value::<HttpResponse>(value) {
                        Ok(response) if response.is_success() => match yapfast_pdk::http::body(&response) {
                            Ok(bytes) => read_database(&String::from_utf8_lossy(&bytes)),
                            Err(error) => Err(format!("its answer couldn't be read: {error}")),
                        },
                        Ok(response) => Err(format!("it answered {}", response.status)),
                        Err(error) => Err(format!("the answer made no sense: {error}")),
                    },
                    HostReturn::Error { message } => Err(message),
                    HostReturn::Denied { reason } => Err(reason),
                    _ => Err("Yapfast gave an answer this plugin didn't expect".to_owned()),
                };
                match outcome {
                    Ok(database) => {
                        self.database = database;
                        self.database_at = kit::now_ms();
                        let kept = json!({ "table": zones::ZONES.len(), "at": self.database_at, "data": pack(&self.database) });
                        self.host.put("database", &kept);
                        self.database_state = format!("{} time zones, read just now.", people_s(self.database.len()));
                        kit::redecorate();
                        self.draw_section();
                        if std::mem::take(&mut self.refresh_asked) {
                            ui::toast("Timezones refreshed successfully!");
                        }
                    }
                    Err(why) => {
                        self.database_state = format!("Couldn't read the list: {why}.");
                        if std::mem::take(&mut self.refresh_asked) {
                            ui::toast("Timezones Failed to refresh!");
                        }
                    }
                }
                self.draw_page();
            }
            "friends" => {
                if let HostReturn::Ok(Value::Array(friends)) = answer {
                    self.avatars = friends
                        .iter()
                        .filter_map(|friend| Some((friend["id"].as_str()?.to_owned(), friend["avatar"].as_str()?.to_owned())))
                        .collect();
                    self.friends = friends
                        .iter()
                        .filter_map(|friend| Some((friend["id"].as_str()?.to_owned(), friend["name"].as_str()?.to_owned())))
                        .collect();
                    self.friends.sort_by_key(|(_, name)| name.to_lowercase());
                    self.friends.truncate(64);
                    self.draw_page();
                } else {
                    yapfast_pdk::log::warn(format!("the friends list didn't come: {answer:?}"));
                }
            }
            _ => {}
        }
    }

    /// One person's time, as the original's on their profile: the time, its
    /// zone's short name, the long time on hover; nothing when no zone is
    /// known or it's yours and Show Own Timezone is off.
    fn section_for(&self, person: &str) -> Option<Value> {
        if bare(person) == self.me && !self.host.boolean("show_own") {
            return None;
        }
        let zone = self.zone_of(person)?;
        let (short, tip) = describe(zone, kit::now_ms(), self.look(), self.system_zone.as_deref());
        // `local` is set apart in italics, as the original does.
        let shown = if short == "local" { "*local*".to_owned() } else { short };
        Some(ui::tree([ui::row([ui::tip(ui::muted(&shown), &tip)])]))
    }

    /// The section of each profile that opened lately, drawn for that person
    /// alone (`profile_open`); none for everyone.
    fn draw_section(&self) {
        if !self.host.boolean("profile_time") {
            ui::clear_slot("profile.section");
            return;
        }
        for (person, _) in &self.shown {
            match self.section_for(person) {
                Some(tree) => ui::set_slot_for("profile.section", person, tree),
                None => ui::clear_slot_for("profile.section", person),
            }
        }
    }

    /// A profile of `person` opened (or their time was asked for): their
    /// section is drawn and ticks each minute for an hour.
    fn show(&mut self, person: &str) {
        self.learn_name(person);
        let name = self.name_of(person);
        self.shown.retain(|(shown, _)| bare(shown) != bare(person));
        self.shown.push((person.to_owned(), name));
        if self.shown.len() > 4 {
            self.shown.remove(0);
        }
        if self.ticks == 0 {
            kit::post(method::TIMERS_EVERY, json!({ "interval_ms": 60_000, "tag": "clock" }));
        }
        self.ticks = TICKS;
        self.draw_section();
    }

    fn open_picker(&mut self, person: &str) {
        self.learn_name(person);
        let chosen = self.zone_of(person).or_else(|| self.system_zone.as_deref().and_then(tz::find));
        let region = chosen
            .and_then(|zone| self.regions.iter().position(|region| region.zones.contains(&zone)))
            .unwrap_or(0);
        self.picker = Some(Picker {
            person: person.to_owned(),
            name: self.name_of(person),
            region,
            chosen,
            search: String::new(),
        });
        self.draw_picker();
    }

    fn draw_picker(&self) {
        let Some(picker) = &self.picker else { return };
        let now = kit::now_ms();
        // As the original's options: `Europe/Berlin (CET)`.
        let option = |zone: usize| format!("{} ({})", tz::name(zone), tz::at(zone, (now / 1000) as i64).short);
        // The search narrows the list; with none, the chosen zone's region.
        let mut zones: Vec<usize> = if picker.search.trim().is_empty() {
            self.regions.get(picker.region).map(|region| region.zones.clone()).unwrap_or_default()
        } else {
            tz::search(&picker.search, OPTIONS)
        };
        if let Some(chosen) = picker.chosen
            && !zones.contains(&chosen)
        {
            zones.insert(0, chosen);
        }
        zones.truncate(OPTIONS);
        let options: Vec<String> = zones.iter().map(|zone| option(*zone)).collect();
        let options: Vec<&str> = options.iter().map(String::as_str).collect();
        let chosen = picker.chosen.map(option).unwrap_or_default();
        let mut rows = vec![
            ui::row([ui::title("Timezones")]),
            ui::row([ui::heading("Select Timezone")]),
            ui::row([ui::input("search", "Search", &picker.search)]),
        ];
        if options.is_empty() {
            rows.push(ui::row([ui::muted("No results found")]));
        } else {
            rows.push(ui::row([ui::fill(ui::dropdown("zone", "Select a Timezone", &options, &chosen))]));
        }
        rows.push(ui::row([
            ui::at_end(ui::danger("remove", "Delete timezone")),
            ui::at_end(ui::enabled(ui::primary("save", "Save"), picker.chosen.is_some())),
        ]));
        ui::dialog_about(&picker.person, ui::tree(rows));
    }

    fn picker_input(&mut self, id: &str, value: &str) {
        let Some(picker) = self.picker.as_mut() else { return };
        match id {
            "search" => picker.search = value.to_owned(),
            "zone" => {
                let name = value.split(" (").next().unwrap_or(value);
                if let Some(zone) = tz::find(name) {
                    picker.chosen = Some(zone);
                    if let Some(index) = self.regions.iter().position(|region| region.zones.contains(&zone)) {
                        picker.region = index;
                    }
                }
            }
            "save" => {
                let (Some(zone), person, name) = (picker.chosen, picker.person.clone(), picker.name.clone()) else { return };
                self.saved.insert(bare(&person), Saved { zone: tz::name(zone).to_owned(), name });
                self.after_change(&person, None);
                return;
            }
            "remove" => {
                let person = picker.person.clone();
                self.saved.remove(&bare(&person));
                self.after_change(&person, None);
                return;
            }
            _ => return,
        }
        self.draw_picker();
    }

    fn after_change(&mut self, person: &str, said: Option<&str>) {
        self.host.put("zones", &self.saved);
        self.picker = None;
        ui::clear_slot("dialog");
        if let Some(said) = said {
            ui::toast(said);
        }
        kit::redecorate();
        if self.shown.iter().any(|(shown, _)| bare(shown) == bare(person)) {
            self.draw_section();
        }
        self.draw_page();
    }

    /// The plugin's page: the original's settings in its order, what it
    /// says about the database, then what this port adds.
    fn draw_page(&self) {
        let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
        // The original's settings in its order, in sections; the port's two
        // join the sections they belong to.
        let mut rows = ui::group("Time", [form(&["show_own", "twenty_four", "show_info", "message_time", "recipient_in_dms", "profile_time"])]);
        rows.extend(ui::group("Database", [
            form(&["use_database", "database_url", "prefer_database", "database_hours"]),
            ui::row([ui::setting(
                "Refresh Database Timezones",
                &self.database_state,
                ui::small(ui::secondary("refresh", "Refresh")),
            )]),
            ui::row([ui::muted(
                "To put your own timezone on the shared database, set it on timezone.creations.works.",
            )]),
        ]));
        rows.extend(ui::group("More", [form(&["show_local_name", "seconds"])]));

        let now = kit::now_ms();
        let look = self.look();
        let caption = if self.saved.is_empty() { "Local timezones".to_owned() } else { format!("Local timezones \u{b7} {}", self.saved.len().min(60)) };
        rows.push(ui::row([ui::caption(&caption)]));
        if self.saved.is_empty() {
            rows.push(ui::row([ui::empty_state("clock", "No timezones set yet", "Right-click someone and choose Set local timezone, or pick a friend below.")]));
        } else {
            // Rows are named by their place: an id may hold characters a
            // widget's id can't.
            for (index, (person, saved)) in self.saved.iter().take(60).enumerate() {
                let short = tz::find(&saved.zone).map(|zone| describe(zone, now, look, self.system_zone.as_deref()).0).unwrap_or_default();
                let name = if saved.name.is_empty() { person.as_str() } else { saved.name.as_str() };
                let sub = if short.is_empty() { saved.zone.clone() } else { format!("{} \u{b7} {short}", saved.zone) };
                let avatar = self.friends.iter().find(|(id, _)| bare(id) == *person).and_then(|(id, _)| self.avatars.get(id)).cloned().unwrap_or_default();
                rows.push(ui::row([ui::list_row(
                    &avatar,
                    name,
                    &sub,
                    true,
                    [ui::ghost(&format!("change.{index}"), "Change"), ui::ghost(&format!("forget.{index}"), "Delete")],
                )]));
            }
        }
        if self.friends.is_empty() {
            rows.push(ui::row([ui::muted("Your friends appear here to pick from once Yapfast lists them.")]));
        } else {
            let options: Vec<(String, String)> =
                self.friends.iter().map(|(id, name)| (name.clone(), self.avatars.get(id).cloned().unwrap_or_default())).collect();
            let chosen = if self.friends.iter().any(|(_, name)| *name == self.page_friend) { self.page_friend.as_str() } else { options[0].0.as_str() };
            rows.push(ui::row([ui::setting_with(
                "Set a friend's timezone",
                "",
                [ui::picker_with_icons("friend", "", &options, chosen), ui::small(ui::secondary("add", "Set"))],
            )]));
        }
        if !self.me.is_empty() {
            let mine = match self.zone_of(&self.me) {
                Some(zone) => tz::name(zone).to_owned(),
                None => match &self.system_zone {
                    Some(zone) => format!("Not set. This computer says {zone}."),
                    None => "Not set.".to_owned(),
                },
            };
            rows.push(ui::row([ui::setting("Your timezone", &mine, ui::small(ui::secondary("own", "Set yours")))]));
        }
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn page_input(&mut self, id: &str, value: &str) {
        match id {
            "#opened" => {
                if let Some(answer) = self.host.ask(method::PEOPLE_FRIENDS, json!({}), "friends") {
                    self.reply("friends", answer);
                }
                self.draw_page();
            }
            "friend" => {
                self.page_friend = value.to_owned();
                // The picker shows what the page draws, so draw it again.
                self.draw_page();
            }
            "add" => {
                let person = self
                    .friends
                    .iter()
                    .find(|(_, name)| *name == self.page_friend)
                    .or(self.friends.first())
                    .map(|(id, name)| (id.clone(), name.clone()));
                if let Some((person, name)) = person {
                    self.names.insert(bare(&person), name);
                    self.open_picker(&person);
                }
            }
            "own" => {
                let me = self.me.clone();
                self.names.entry(me.clone()).or_insert_with(|| "you".to_owned());
                self.open_picker(&me);
            }
            "refresh" => {
                self.refresh_asked = true;
                self.fetch_database();
                self.draw_page();
            }
            other => {
                let saved = |prefix: &str| other.strip_prefix(prefix).and_then(|index| index.parse::<usize>().ok()).and_then(|index| self.saved.keys().nth(index).cloned());
                if let Some(person) = saved("change.") {
                    self.open_picker(&person);
                } else if let Some(person) = saved("forget.") {
                    let name = self.name_of(&person);
                    self.saved.remove(&person);
                    self.after_change(&person, Some(&format!("Deleted the timezone set for {name}")));
                }
            }
        }
    }
}

/// `3 h ago`, `12 min ago`.
/// "1 person's", "3 people's".
fn people_s(count: usize) -> String {
    if count == 1 { "1 person's".to_owned() } else { format!("{count} people's") }
}

fn ago(now: u64, then: u64) -> String {
    let minutes = now.saturating_sub(then) / 60_000;
    match minutes {
        0 => "just now".to_owned(),
        1..=59 => format!("{minutes} min ago"),
        _ => format!("{} h ago", minutes / 60),
    }
}

impl Decorate for Timezones {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        self.start();
        let author = bare(&request.author);
        let dm = kit::text::is_dm(&request.room);
        if dm && !request.own && !author.is_empty() {
            let known = self.dm_other.insert(request.room.clone(), author.clone());
            if known.is_none() && self.host.boolean("recipient_in_dms") {
                // Your own messages above theirs were drawn without it.
                kit::redecorate();
            }
        }
        if !self.host.boolean("message_time") {
            return None;
        }
        let person = if request.own || (!self.me.is_empty() && author == self.me) {
            match self.dm_other.get(&request.room) {
                Some(other) if dm && self.host.boolean("recipient_in_dms") => other.clone(),
                _ if self.host.boolean("show_own") => author,
                _ => return None,
            }
        } else {
            author
        };
        let zone = self.zone_of(&person)?;
        let at = sent_at(&request.message).unwrap_or_else(kit::now_ms);
        let (short, tip) = describe(zone, at, self.look(), self.system_zone.as_deref());
        Decoration::author([AuthorBadge::new(&short, "muted").tip(&tip)]).into_answer()
    }
}

impl Plugin for Timezones {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.start();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        self.start();
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            if answers.settings.iter().any(|key| key == "use_database") && self.host.boolean("use_database") && self.database.is_empty() {
                self.load_database();
            }
            kit::redecorate();
            self.draw_section();
            self.draw_page();
        }
        for (tag, answer) in answers.replies {
            self.reply(&tag, answer);
        }
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        self.start();
        if tag == "clock" {
            self.ticks = self.ticks.saturating_sub(1);
            if self.ticks == 0 {
                kit::post(method::TIMERS_CANCEL, json!({ "tag": "clock" }));
            }
            self.draw_section();
        }
        Ok(())
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        self.start();
        if let Some(opened) = kit::ProfileOpen::of(&event)
            && self.host.boolean("profile_time")
        {
            self.show(&opened.person);
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        self.start();
        match input {
            Input::Menu { action, target } if action == "set" => self.open_picker(&target),
            Input::Menu { action, target } if action == "time" => {
                self.show(&target);
                let name = self.name_of(&target);
                match self.zone_of(&target) {
                    Some(zone) => {
                        let (short, tip) = describe(zone, kit::now_ms(), self.look(), self.system_zone.as_deref());
                        ui::toast(&format!("{name}: {short} · {tip}"));
                    }
                    None => ui::toast(&format!("No timezone is known for {name}: choose Set local timezone in their menu")),
                }
            }
            Input::Widget { slot, id, value, .. } if slot == "dialog" => self.picker_input(&id, &value),
            Input::Dismissed { slot } if slot == "dialog" => self.picker = None,
            Input::Widget { slot, id, value, .. } if slot == "settings.page" => self.page_input(&id, &value),
            _ => {}
        }
    }
}

yapfast_plugin!(Timezones);
kit::export!(decorate: Timezones);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_database_is_read_and_packed() {
        let database = read_database(r#"{"175928847299117063":{"username":"a","timezone":"Europe/London"},"2":{"timezone":"Mars/Olympus"},"x":{"timezone":"UTC"},"3":{"username":"b"}}"#).unwrap();
        assert_eq!(database.len(), 1);
        let london = tz::find("Europe/London").unwrap() as u16;
        assert_eq!(database.get(&175928847299117063), Some(&london));
        assert_eq!(unpack(&pack(&database)), database);
        assert!(unpack("1:99999,nonsense,2:").is_empty());
        assert!(read_database("[]").is_err());
    }

    #[test]
    fn a_message_says_its_authors_time() {
        let berlin = tz::find("Europe/Berlin").unwrap();
        // 2026-01-01 12:00 UTC.
        let noon = 1_767_268_800_000;
        let look = Look { style: Style { twenty_four: true, seconds: false }, info: true, name_local: false };
        assert_eq!(describe(berlin, noon, look, None).0, "13:00 CET");
        assert_eq!(describe(berlin, noon, look, Some("Europe/Berlin")).0, "local");
        assert!(describe(berlin, noon, look, Some("Europe/Berlin")).1.ends_with("(Your local timezone)"));
        assert_eq!(describe(berlin, noon, Look { name_local: true, ..look }, Some("Europe/Berlin")).0, "13:00 CET");
        assert_eq!(describe(berlin, noon, Look { info: false, ..look }, None).0, "13:00");
        let (_, tip) = describe(berlin, noon, look, None);
        assert_eq!(tip, "Thursday 1 January 2026, 13:00");
        assert_eq!(sent_at("175928847299117063"), Some((175928847299117063u64 >> 22) + 1_420_070_400_000));
        assert_eq!(bare("discord:175928847299117063"), "175928847299117063");
        assert_eq!(ago(10 * 3_600_000, 0), "10 h ago");
    }
}
