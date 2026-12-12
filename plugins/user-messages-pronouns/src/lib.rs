//! User Messages Pronouns: pronouns beside names in chat.
//!
//! Re-implemented from the behaviour of Vencord's UserMessagesPronouns and
//! the PronounDB plugin it grew from (GPL-3.0); no code of either is used.
//! Discord's pronouns come from `people.profile` (the server profile's, which
//! Yapfast prefers over the account's), PronounDB's from its lookup API, 50
//! people a request and two seconds apart, as PronounDB asks. A decoration
//! has 16 ms, so it answers from what is kept, asks for the rest, and asks
//! Yapfast to decorate again when an answer lands.

use std::collections::{HashMap, HashSet, VecDeque};

use kit::{AuthorBadge, Decorate, DecorateRequest, Decoration, Host, Identify, IdentityRequest, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::http::HttpRequest;
use yapfast_pdk::json::{self, Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// How long an answer is trusted.
const FRESH_MS: u64 = 30 * 60_000;
/// Profile reads in flight at once.
const IN_FLIGHT: usize = 1;
/// The pause after each profile read, so scrolling a busy server never fires a burst.
const PACE_MS: u64 = 1500;
/// New profile reads allowed in one window.
const READS_PER_WINDOW: usize = 60;
/// The window those reads are counted over.
const READ_WINDOW_MS: u64 = 10 * 60_000;
/// People in one PronounDB request.
const BATCH: usize = 50;
/// People remembered before the oldest answers are let go.
const MOST_KEPT: usize = 4000;

/// Drops the reads that have left the window, and says whether the cap is reached.
pub fn window_full(times: &mut VecDeque<u64>, now: u64) -> bool {
    while times.front().is_some_and(|at| now.saturating_sub(*at) >= READ_WINDOW_MS) {
        times.pop_front();
    }
    times.len() >= READS_PER_WINDOW
}

/// Pronouns in the case asked: `lowercase`, `capitalized` (each part's first
/// letter), or as they were written.
pub fn formatted(pronouns: &str, format: &str) -> String {
    let one_line: String = pronouns.split(['\n', '\r']).map(str::trim).filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" ");
    match format {
        "lowercase" => one_line.to_lowercase(),
        "capitalized" => {
            let mut out = String::with_capacity(one_line.len());
            let mut start = true;
            for c in one_line.chars() {
                if start && c.is_alphabetic() {
                    out.extend(c.to_uppercase());
                    start = false;
                } else {
                    out.push(c);
                    start = c == '/' || c == ' ' || c == '-';
                }
            }
            out
        }
        _ => one_line,
    }
}

/// What a PronounDB set of codes says: the words for a badge, and the whole
/// sentence for its tooltip; `None` when no pronouns are set.
pub fn pronoundb_words(codes: &[String], format: &str) -> Option<(String, String)> {
    let full = |code: &str| -> Option<(&'static str, &'static str)> {
        Some(match code {
            "he" => ("He/Him", "He/Him"),
            "it" => ("It/Its", "It/Its"),
            "she" => ("She/Her", "She/Her"),
            "they" => ("They/Them", "They/Them"),
            "any" => ("Any pronouns", "Any pronouns"),
            "other" => ("Other pronouns", "Other pronouns"),
            "ask" => ("Ask me", "Ask me my pronouns"),
            "avoid" => ("Use my name", "Avoid pronouns, use my name"),
            _ => return None,
        })
    };
    let codes: Vec<&str> = codes.iter().map(String::as_str).filter(|code| full(code).is_some()).collect();
    match codes.as_slice() {
        [] => None,
        [one] => {
            let (short, sentence) = full(one)?;
            let special = matches!(*one, "any" | "other" | "ask" | "avoid");
            let short = if special || format != "lowercase" { short.to_owned() } else { short.to_lowercase() };
            Some((short, sentence.to_owned()))
        }
        many => {
            let joined = many.iter().map(|code| formatted(code, "capitalized")).collect::<Vec<_>>().join("/");
            let shown = if format == "lowercase" { joined.to_lowercase() } else { joined.clone() };
            Some((shown, joined))
        }
    }
}

/// PronounDB's answer, `{ "<id>": { "sets": { "en": ["he", "they"] } } }`,
/// as each asked id's English set (empty for one it doesn't know).
pub fn read_pronoundb(body: &str, asked: &[String]) -> HashMap<String, Vec<String>> {
    let answer: Value = json::from_str(body).unwrap_or(Value::Null);
    asked
        .iter()
        .map(|id| {
            let codes = answer[id.as_str()]["sets"]["en"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect();
            (id.clone(), codes)
        })
        .collect()
}

/// Which answer shows, for a source setting: Discord's, PronounDB's, or one
/// preferred over the other.
pub fn choose<'a>(source: &str, discord: Option<&'a str>, pronoundb: Option<&'a str>) -> Option<(&'a str, bool)> {
    let discord = discord.filter(|text| !text.trim().is_empty()).map(|text| (text, false));
    let pronoundb = pronoundb.map(|text| (text, true));
    match source {
        "pdb" => pronoundb,
        "prefer_pdb" => pronoundb.or(discord),
        "prefer_discord" => discord.or(pronoundb),
        _ => discord,
    }
}

fn bare(id: &str) -> &str {
    kit::text::discord_id(id).unwrap_or(id)
}

#[derive(Default)]
struct Pronouns {
    host: Host,
    /// Discord's pronouns by (server, person); `None` for none set.
    discord: HashMap<(String, String), (u64, Option<String>)>,
    /// PronounDB's codes by person.
    pronoundb: HashMap<String, (u64, Vec<String>)>,
    bots: HashSet<String>,
    queue: VecDeque<(String, String)>,
    reading: HashSet<(String, String)>,
    /// When profile reads were sent, for the cap.
    read_times: VecDeque<u64>,
    /// A "pump" timer is running: the next read waits for it.
    pump_waiting: bool,
    capped_logged: bool,
    asked: HashSet<(String, String)>,
    pdb_queue: VecDeque<String>,
    pdb_asked: HashSet<String>,
    pdb_waiting: bool,
    /// The ids of the PronounDB request in flight.
    pdb_batch: Vec<String>,
    /// People whose profile card asked while PronounDB hadn't answered.
    cards: HashSet<String>,
    /// The time as last read, in a reply or the minute's tick: a decoration
    /// has 16 ms and asks Yapfast nothing it can keep, the clock included.
    clock: u64,
}

impl Pronouns {
    fn fresh(&self, at: u64) -> bool {
        self.clock == 0 || self.clock.saturating_sub(at) < FRESH_MS
    }

    fn tick_clock(&mut self) -> u64 {
        let now = kit::now_ms();
        if now > 0 {
            self.clock = now;
        }
        self.clock
    }

    fn ask(&mut self, method: &str, payload: Value, tag: &str) {
        if let Some(answer) = self.host.ask(method, payload, tag) {
            self.reply(tag, answer);
        }
    }

    fn uses_discord(source: &str) -> bool {
        source != "pdb"
    }

    fn uses_pronoundb(source: &str) -> bool {
        source != "discord"
    }

    /// Discord's pronouns for someone, asking when they aren't kept.
    fn discord_for(&mut self, server: &str, person: &str) -> Option<String> {
        let key = (server.to_owned(), person.to_owned());
        match self.discord.get(&key) {
            Some((at, pronouns)) if self.fresh(*at) => return pronouns.clone(),
            Some(_) => {
                self.asked.remove(&key);
            }
            None => {}
        }
        if self.asked.insert(key.clone()) {
            self.queue.push_back(key);
            self.pump();
        }
        self.discord.get(&(server.to_owned(), person.to_owned())).and_then(|(_, pronouns)| pronouns.clone())
    }

    /// PronounDB's codes for someone, asking when they aren't kept.
    fn pronoundb_for(&mut self, person: &str) -> Option<Vec<String>> {
        match self.pronoundb.get(person) {
            Some((at, codes)) if self.fresh(*at) => return Some(codes.clone()),
            Some(_) => {
                self.pdb_asked.remove(person);
            }
            None => {}
        }
        if kit::text::is_snowflake(person) && self.pdb_asked.insert(person.to_owned()) {
            self.pdb_queue.push_back(person.to_owned());
            if !self.pdb_waiting {
                self.pdb_waiting = true;
                // A moment for the rest of the screen to queue up beside it.
                kit::post(method::TIMERS_AFTER, json!({ "interval_ms": 300, "tag": "pronoundb" }));
            }
        }
        self.pronoundb.get(person).map(|(_, codes)| codes.clone())
    }

    /// Sends at most one profile read, then waits `PACE_MS` for the next.
    fn pump(&mut self) {
        if self.pump_waiting || self.reading.len() >= IN_FLIGHT {
            return;
        }
        let now = self.clock;
        if window_full(&mut self.read_times, now) {
            if !self.capped_logged {
                self.capped_logged = true;
                yapfast_pdk::log::warn(format!("Discord pronouns: {READS_PER_WINDOW} profile reads in 10 minutes; the rest wait"));
            }
            let wait = self.read_times.front().map(|at| (at + READ_WINDOW_MS).saturating_sub(now)).unwrap_or(0).max(PACE_MS);
            self.pump_waiting = true;
            kit::post(method::TIMERS_AFTER, json!({ "interval_ms": wait, "tag": "pump" }));
            return;
        }
        self.capped_logged = false;
        let Some((server, person)) = self.queue.pop_front() else { return };
        self.read_times.push_back(now);
        self.reading.insert((server.clone(), person.clone()));
        self.pump_waiting = true;
        kit::post(method::TIMERS_AFTER, json!({ "interval_ms": PACE_MS, "tag": "pump" }));
        let payload = if server.is_empty() { json!({ "person": person }) } else { json!({ "person": person, "server": server }) };
        self.ask(method::PEOPLE_PROFILE, payload, &format!("profile:{server}:{person}"));
    }

    fn send_pronoundb(&mut self) {
        if !self.pdb_batch.is_empty() {
            return;
        }
        let batch: Vec<String> = (0..BATCH).map_while(|_| self.pdb_queue.pop_front()).collect();
        if batch.is_empty() {
            self.pdb_waiting = false;
            return;
        }
        let request = HttpRequest::get(format!("https://pronoundb.org/api/v2/lookup?platform=discord&ids={}", batch.join(",")))
            .with_header("Accept", "application/json")
            .with_header("X-PronounDB-Source", "Yapfast-Ports/1.0 (UserMessagesPronouns)");
        self.pdb_batch = batch;
        self.ask(method::HTTP_FETCH, json::to_value(&request).unwrap_or(Value::Null), "pronoundb");
    }

    fn trim(&mut self) {
        if self.discord.len() > MOST_KEPT {
            self.discord.clear();
            self.asked.clear();
        }
        if self.pronoundb.len() > MOST_KEPT {
            self.pronoundb.clear();
            self.pdb_asked.clear();
        }
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        if let Some(rest) = tag.strip_prefix("profile:") {
            let Some((server, person)) = rest.split_once(':') else { return };
            let key = (server.to_owned(), person.to_owned());
            self.reading.remove(&key);
            let pronouns = match &answer {
                HostReturn::Ok(profile) => profile["pronouns"].as_str().map(str::to_owned).filter(|text| !text.trim().is_empty()),
                _ => None,
            };
            // A bot's line is never a person's pronouns.
            if let Some(HostReturn::Ok(seen)) = self.host.ask(method::PEOPLE_GET, json!({ "person": person }), "person")
                && seen["bot"].as_bool() == Some(true)
            {
                self.bots.insert(person.to_owned());
            }
            let changed = self.discord.get(&key).map(|(_, kept)| kept) != Some(&pronouns);
            let now = self.tick_clock();
            self.discord.insert(key, (now, pronouns));
            self.trim();
            if changed {
                kit::redecorate();
            }
            return;
        }
        if tag == "pronoundb" {
            let batch = std::mem::take(&mut self.pdb_batch);
            let read = match kit::body_text(answer) {
                Ok((200, body)) => read_pronoundb(&body, &batch),
                Ok((status, _)) => {
                    yapfast_pdk::log::warn(format!("PronounDB answered {status}"));
                    batch.iter().map(|id| (id.clone(), Vec::new())).collect()
                }
                Err(why) => {
                    yapfast_pdk::log::warn(format!("PronounDB: {why}"));
                    batch.iter().map(|id| (id.clone(), Vec::new())).collect()
                }
            };
            let now = self.tick_clock();
            let mut any = false;
            for (id, codes) in read {
                any |= !codes.is_empty();
                if self.cards.remove(&id) && !codes.is_empty() {
                    kit::refresh_identity(Some(&id));
                }
                self.pronoundb.insert(id, (now, codes));
            }
            self.trim();
            if any {
                kit::redecorate();
            }
            if self.pdb_queue.is_empty() {
                self.pdb_waiting = false;
            } else {
                kit::post(method::TIMERS_AFTER, json!({ "interval_ms": 2000, "tag": "pronoundb" }));
            }
        }
    }

    /// The badge words and tooltip for someone in a server, from what is kept.
    fn shown(&mut self, server: &str, person: &str) -> Option<(String, String)> {
        let source = self.host.string("source");
        let format = self.host.string("format");
        let discord = if Self::uses_discord(&source) { self.discord_for(server, person) } else { None };
        let pronoundb = if Self::uses_pronoundb(&source) { self.pronoundb_for(person) } else { None };
        let pdb_words = pronoundb.as_deref().and_then(|codes| pronoundb_words(codes, &format));
        let (text, from_pdb) = choose(&source, discord.as_deref(), pdb_words.as_ref().map(|(short, _)| short.as_str()))?;
        if from_pdb {
            let sentence = pdb_words.as_ref().map(|(_, sentence)| sentence.clone()).unwrap_or_default();
            Some((text.to_owned(), format!("Pronouns · PronounDB: {sentence}")))
        } else {
            Some((formatted(text, &format), "Pronouns".to_owned()))
        }
    }
}

impl Decorate for Pronouns {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        if !self.host.boolean("messages") || (request.own && !self.host.boolean("self")) {
            return None;
        }
        let person = bare(&request.author).to_owned();
        if self.bots.contains(&person) {
            return None;
        }
        let server = match kit::text::room_parts(&request.room) {
            Some((server, _)) if server != "@me" => bare(server).to_owned(),
            _ => String::new(),
        };
        let (text, tooltip) = self.shown(&server, &person)?;
        Decoration::author([AuthorBadge::new(&text, &self.host.string("tone")).tip(&tooltip)]).into_answer()
    }
}

impl Identify for Pronouns {
    fn identity(&mut self, request: IdentityRequest) -> Option<Value> {
        let source = self.host.string("source");
        if !self.host.boolean("profile") || !Self::uses_pronoundb(&source) || (request.own && !self.host.boolean("self")) {
            return None;
        }
        let person = bare(&request.person).to_owned();
        let codes = match self.pronoundb_for(&person) {
            Some(codes) => codes,
            None => {
                self.cards.insert(person);
                return None;
            }
        };
        let format = self.host.string("format");
        let (short, _) = pronoundb_words(&codes, &format)?;
        // Discord's own stay on the card unless PronounDB is preferred.
        if source == "prefer_discord" {
            let server = request.server.as_deref().map(bare).unwrap_or_default().to_owned();
            if self.discord.get(&(server, person)).is_some_and(|(_, kept)| kept.is_some()) {
                return None;
            }
        }
        Some(json!({ "pronouns": short }))
    }
}

/// The settings page: the manifest's form in two groups.
fn page() {
    let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
    let mut rows = ui::group("Pronouns", [form(&["format", "source", "tone"])]);
    rows.extend(ui::group("Where they show", [form(&["self", "messages", "profile"])]));
    ui::set_slot("settings.page", ui::tree(rows));
}

impl Plugin for Pronouns {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        page();
        self.tick_clock();
        kit::post(method::TIMERS_EVERY, json!({ "interval_ms": 60_000, "tag": "clock" }));
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            kit::redecorate();
            if answers.settings.iter().any(|key| key == "source" || key == "format" || key == "profile" || key == "self") {
                kit::refresh_identity(None);
            }
        }
        for (tag, answer) in answers.replies {
            self.reply(&tag, answer);
        }
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        match tag {
            "pronoundb" => self.send_pronoundb(),
            "pump" => {
                self.pump_waiting = false;
                self.tick_clock();
                self.pump();
            }
            "clock" => {
                self.tick_clock();
            }
            _ => {}
        }
        Ok(())
    }
}

yapfast_plugin!(Pronouns);
kit::export!(decorate: Pronouns);
kit::export!(identity: Pronouns);

#[cfg(test)]
mod tests {
    use super::*;

    fn codes(list: &[&str]) -> Vec<String> {
        list.iter().map(|code| code.to_string()).collect()
    }

    #[test]
    fn sixty_reads_per_ten_minutes() {
        let mut times: VecDeque<u64> = (0..60).map(|n| 1_000 + n).collect();
        assert!(window_full(&mut times, 2_000), "the 61st waits");
        assert_eq!(times.len(), 60);
        assert!(!window_full(&mut times, 1_000 + READ_WINDOW_MS + 30), "the oldest have left the window");
        assert_eq!(times.len(), 29);
    }

    #[test]
    fn formats() {
        assert_eq!(formatted("She/Her\n", "lowercase"), "she/her");
        assert_eq!(formatted("she/they", "capitalized"), "She/They");
        assert_eq!(formatted("he/him ✨", "as_written"), "he/him ✨");
        assert_eq!(pronoundb_words(&codes(&["he"]), "lowercase"), Some(("he/him".into(), "He/Him".into())));
        assert_eq!(pronoundb_words(&codes(&["she", "they"]), "lowercase").unwrap().0, "she/they");
        assert_eq!(pronoundb_words(&codes(&["she", "they"]), "capitalized").unwrap().0, "She/They");
        assert_eq!(pronoundb_words(&codes(&["avoid"]), "lowercase"), Some(("Use my name".into(), "Avoid pronouns, use my name".into())));
        assert_eq!(pronoundb_words(&codes(&[]), "lowercase"), None);
        assert_eq!(pronoundb_words(&codes(&["unspecified"]), "lowercase"), None);
    }

    #[test]
    fn sources() {
        assert_eq!(choose("discord", Some("she/her"), Some("he/him")), Some(("she/her", false)));
        assert_eq!(choose("prefer_pdb", Some("she/her"), Some("he/him")), Some(("he/him", true)));
        assert_eq!(choose("prefer_pdb", Some("she/her"), None), Some(("she/her", false)));
        assert_eq!(choose("prefer_discord", Some(" "), Some("he/him")), Some(("he/him", true)));
        assert_eq!(choose("pdb", Some("she/her"), None), None);
        let read = read_pronoundb(r#"{"1":{"sets":{"en":["they"]}},"3":{}}"#, &codes(&["1", "2"]));
        assert_eq!(read["1"], codes(&["they"]));
        assert!(read["2"].is_empty());
    }
}
