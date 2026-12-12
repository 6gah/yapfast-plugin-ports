//! Message Logger Enhanced: deleted messages stay, edits and ghost pings are
//! remembered, and a log window searches them.
//!
//! Re-implemented from the behaviour of Equicord's MessageLoggerEnhanced and
//! the MessageLogger it builds on (Vencord's, with Equicord's edit diffs), all
//! GPL-3.0; no code of them is used. Yapfast keeps a deleted row on screen for
//! a plugin with `messages.retain`, drawn as `messages.retain_style` says; this
//! plugin keeps what messages said, decides which are logged (the whitelist
//! and blacklist of servers, channels and people, bots, webhooks, muted
//! places), keeps deleted pictures, and has the log window.
//!
//! Message Logger (the other port) does much of the same: running both logs
//! every message twice. Use one.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

use kit::people;
use kit::scope::{self, Named};
use kit::text::server_id;
use kit::{Decorate, DecorateRequest, Decoration, Host, form, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

pub mod diff;
pub mod model;
pub mod query;
pub mod rules;
pub mod split;
pub mod time;
pub mod view;

use model::{Edit, FileRef, Rec, Said, Status};
use rules::{Ids, Muted, Rules, Subject, World, should_ignore};

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// Messages kept in memory for what they said, at most.
const SEEN_MAX: usize = 5000;
/// Records kept, at most, whatever Message Limit says (0 asks for no limit).
pub const MOST_KEPT: usize = 5000;
/// What the log may weigh once written: the plugin's store holds 16 MiB.
const LOG_BYTES: usize = 8 << 20;
/// One stored value is one answer, and an answer is one frame (1 MiB): the log
/// is stored in pieces of about this many bytes.
const SHARD_BYTES: usize = 250_000;
/// A log lighter than this (roughly, in bytes) is written at once; a heavier one
/// waits a moment, so a burst of deletions is one write.
const WRITE_AT_ONCE: usize = 100_000;
/// What the kept pictures may weigh all together.
const FILES_BYTES: u64 = 6 << 20;
/// Rooms whose messages count as loaded, as a client keeps the ones it opened.
const OPENED: usize = 12;
/// The most a log file import reads, in bytes.
const IMPORT_MOST: u64 = 24 << 20;
/// What a save holds (768 KiB), less the call's own words.
const SAVE_BYTES: usize = 700_000;

/// The settings pages' sections: a caption over the manifest form of its keys.
const DELETED_AND_EDITED: &[&str] = &[
    "delete_style", "strike_deleted", "fade_deleted", "deleted_tag", "log_deletes", "collapse_deleted", "log_edits", "inline_edits", "max_edits",
    "show_edit_diffs", "separated_diffs",
];
const WHAT_IS_LOGGED: &[&str] = &[
    "save_messages", "ignore_bots", "ignore_webhooks", "ignore_self", "ignore_self_edits", "ignore_muted_guilds", "ignore_muted_channels",
    "always_log_dms", "always_log_current_channel", "cache_messages_from_servers", "cache_limit",
];
const SAVED_LOGS: &[&str] = &[
    "message_limit", "time_cleanup_minutes", "preserve_current_channel", "clear_logs_on_restart", "save_images", "attachment_size_limit_kb",
    "attachment_file_extensions", "permanently_remove_log_by_default", "hide_message_from_message_loggers", "hide_message_replacement",
];
const THE_WINDOW: &[&str] = &["sort_newest", "show_where_message_is_from", "messages_to_display_at_once", "export_format", "notify_ghost_pings"];
/// Every section's keys, for the test that says none is left out.
pub const SECTIONS: &[(&str, &[&str])] = &[
    ("Deleted and edited messages", DELETED_AND_EDITED),
    ("What is logged", WHAT_IS_LOGGED),
    ("Saved logs", SAVED_LOGS),
    ("The log window", THE_WINDOW),
];

/// A conversation as `rooms.list` names it.
#[derive(Clone, Debug, Default)]
struct RoomInfo {
    name: String,
    dm: bool,
}

/// What a Clear logs alert is asked about.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Clear {
    /// The messages the window shows now, by id.
    Visible(Vec<String>),
    All,
    /// The settings page's Clear logs.
    Page,
    /// Every message of one conversation (a channel menu's Clear message log).
    Room(String),
}

/// An import being read.
struct Reading {
    body: u64,
    offset: u64,
    splitter: split::Splitter,
    found: Vec<Rec>,
    skipped: usize,
}

struct Logger {
    host: Host,
    /// The log, oldest first, read in `activate` (`None` while it could not be read).
    log: Option<Vec<Rec>>,
    /// What each stored piece of the log held when it was last written.
    written: Vec<String>,
    /// A write is waiting for its timer.
    save_due: bool,
    seen: HashMap<String, Said>,
    order: VecDeque<String>,
    rooms: HashMap<String, RoomInfo>,
    server_names: HashMap<String, String>,
    server_icons: HashMap<String, String>,
    muted: Muted,
    muted_at: u64,
    current: Option<String>,
    opened: VecDeque<String>,
    /// People seen writing, offered to the people pickers.
    people_seen: BTreeMap<String, (String, String)>,
    fed: HashSet<String>,
    white_scope: scope::Picker,
    black_scope: scope::Picker,
    white_people: people::Picker,
    black_people: people::Picker,
    // The log window.
    tab: Status,
    filter: String,
    offset: usize,
    selected: Option<String>,
    drawn: Vec<String>,
    window_open: bool,
    clearing: Option<Clear>,
    exporting: bool,
    /// Rows left out of view for good or until a restart, by message id.
    hidden: HashSet<String>,
    /// Messages whose edit lines were cleared for now.
    cleared: HashSet<String>,
    /// Conversations whose deleted messages were opened up (Collapse Deleted).
    expanded: HashSet<String>,
    /// Messages this plugin edited and deleted itself (Hide From Message Loggers).
    hiding: HashSet<String>,
    /// The offset east of UTC, in minutes, the window's times use.
    offset_minutes: i64,
    last_cleanup: u64,
    reading: Option<Reading>,
}

impl Default for Logger {
    fn default() -> Self {
        let scope_labels = scope::Labels {
            mode: String::new(),
            except: String::new(),
            only: String::new(),
            servers: "Servers".into(),
            channels: "Channels and DMs".into(),
            empty_except: "None yet.".into(),
            empty_only: "None yet.".into(),
        };
        let people_labels = || people::Labels {
            mode: String::new(),
            list: "Users".into(),
            add: "Add a user".into(),
            search: "Search for a user".into(),
            empty_except: "None yet.".into(),
            empty_only: "None yet.".into(),
            ..people::Labels::default()
        };
        Logger {
            host: Host::default(),
            log: None,
            written: Vec::new(),
            save_due: false,
            seen: HashMap::new(),
            order: VecDeque::new(),
            rooms: HashMap::new(),
            server_names: HashMap::new(),
            server_icons: HashMap::new(),
            muted: Muted::default(),
            muted_at: 0,
            current: None,
            opened: VecDeque::new(),
            people_seen: BTreeMap::new(),
            fed: HashSet::new(),
            white_scope: scope::Picker::named("white_scope").labels(scope_labels.clone()).fixed(true),
            black_scope: scope::Picker::named("black_scope").labels(scope_labels).fixed(false),
            white_people: people::Picker::named("white_people").labels(people_labels()).fixed(true),
            black_people: people::Picker::named("black_people").labels(people_labels()).fixed(false),
            tab: Status::Deleted,
            filter: String::new(),
            offset: 0,
            selected: None,
            drawn: Vec::new(),
            window_open: false,
            clearing: None,
            exporting: false,
            hidden: HashSet::new(),
            cleared: HashSet::new(),
            expanded: HashSet::new(),
            hiding: HashSet::new(),
            offset_minutes: 0,
            last_cleanup: 0,
            reading: None,
        }
    }
}

struct Places<'a> {
    rooms: &'a HashMap<String, RoomInfo>,
    servers: &'a HashMap<String, String>,
}

impl query::Names for Places<'_> {
    fn channel(&self, room: &str) -> Option<String> {
        self.rooms.get(room).map(|info| info.name.clone())
    }
    fn server(&self, server: &str) -> Option<String> {
        self.servers.get(server).cloned()
    }
}

/// Splits the log into saves of at most `SAVE_BYTES`: Equicord's file for
/// each, `{ "messages": [ ... ] }`.
pub fn export_parts(log: &[Rec]) -> Vec<(String, usize)> {
    let mut parts = Vec::new();
    let mut body = String::new();
    let mut count = 0;
    for rec in log {
        let item = model::to_equicord(rec).to_string();
        if count > 0 && body.len() + item.len() + 16 > SAVE_BYTES {
            parts.push((close_file(&body), count));
            body.clear();
            count = 0;
        }
        body.push_str(if count == 0 { "    " } else { ",\n    " });
        body.push_str(&item);
        count += 1;
    }
    parts.push((close_file(&body), count));
    parts
}

fn close_file(records: &str) -> String {
    format!("{{\n  \"messages\": [\n{records}\n  ]\n}}")
}

impl Logger {
    fn on(&self, key: &str) -> bool {
        self.host.boolean(key)
    }

    fn log(&self) -> &[Rec] {
        self.log.as_deref().unwrap_or(&[])
    }

    fn log_mut(&mut self) -> &mut Vec<Rec> {
        self.log.get_or_insert_with(Vec::new)
    }

    fn find(&self, id: &str) -> Option<usize> {
        self.log().iter().position(|rec| rec.id == id)
    }

    /// Reads the log from its stored pieces. `None` when a piece that should be
    /// there could not be read, so what is stored is never written over.
    fn load_log(&mut self) -> Option<Vec<Rec>> {
        let count: u32 = self.host.get("logs.n").unwrap_or(0);
        let mut log = Vec::new();
        self.written.clear();
        for index in 0..count {
            let piece: Vec<Rec> = self.host.get(&format!("logs.{index}"))?;
            self.written.push(yapfast_pdk::json::to_string(&piece).unwrap_or_default());
            log.extend(piece);
        }
        Some(log)
    }

    /// Reads the log if it has not been read yet. Whether it is there.
    fn ensure_log(&mut self) -> bool {
        if self.log.is_none() {
            self.log = self.load_log();
        }
        self.log.is_some()
    }

    /// Writes the log soon: now while it is small, in a moment once a burst of
    /// deletions could make it a write each.
    fn mark_dirty(&mut self) {
        let weight: usize = self.log().iter().map(|rec| rec.body.len() + rec.name.len() + rec.edits.iter().map(|edit| edit.body.len() + 40).sum::<usize>() + 160).sum();
        if weight <= WRITE_AT_ONCE {
            return self.flush();
        }
        if !self.save_due {
            self.save_due = true;
            let _ = yapfast_pdk::timers::after(800, "save");
        }
    }

    /// Writes the log, cut to what the store holds, in pieces: only the ones
    /// that changed.
    fn flush(&mut self) {
        self.save_due = false;
        let Some(log) = self.log.as_mut() else { return };
        let mut sizes: Vec<usize> = log.iter().map(|rec| yapfast_pdk::json::to_string(rec).map_or(0, |text| text.len() + 1)).collect();
        let mut dropped = Vec::new();
        while sizes.iter().sum::<usize>() > LOG_BYTES && log.len() > 1 {
            let cut = (log.len() / 10).max(1);
            dropped.extend(log.drain(..cut));
            sizes.drain(..cut);
        }
        let log = log.clone();
        for rec in dropped {
            self.forget_files(&rec);
        }
        let mut pieces: Vec<(usize, usize)> = Vec::new();
        let (mut start, mut weight) = (0, 0);
        for (at, size) in sizes.iter().enumerate() {
            if weight > 0 && weight + size > SHARD_BYTES {
                pieces.push((start, at));
                (start, weight) = (at, 0);
            }
            weight += size;
        }
        if start < log.len() {
            pieces.push((start, log.len()));
        }
        for (index, (from, to)) in pieces.iter().enumerate() {
            let text = yapfast_pdk::json::to_string(&log[*from..*to]).unwrap_or_default();
            if self.written.get(index) != Some(&text) {
                self.host.put(&format!("logs.{index}"), &log[*from..*to].to_vec());
                if index < self.written.len() {
                    self.written[index] = text;
                } else {
                    self.written.push(text);
                }
            }
        }
        for index in pieces.len()..self.written.len() {
            self.host.remove(&format!("logs.{index}"));
        }
        self.written.truncate(pieces.len());
        self.host.put("logs.n", &(pieces.len() as u32));
    }

    /// How many records the log keeps: Message Limit, 0 being as many as fit.
    fn most(&self) -> usize {
        let limit = self.host.integer("message_limit").max(0) as usize;
        if limit == 0 { MOST_KEPT } else { limit.min(MOST_KEPT) }
    }

    /// Puts `rec` in the log (replacing its older record), keeping it by date.
    fn upsert(&mut self, rec: Rec) {
        let log = self.log_mut();
        match log.iter().position(|old| old.id == rec.id) {
            Some(at) => log[at] = rec,
            None => {
                let at = log.partition_point(|old| old.at <= rec.at);
                log.insert(at, rec);
            }
        }
    }

    /// Time Based Cleanup and Message Limit, then the write.
    fn trim_and_save(&mut self, now: u64) {
        let minutes = self.host.integer("time_cleanup_minutes").max(0) as u64;
        if minutes > 0 && now > 0 && now.saturating_sub(self.last_cleanup) > 60_000 {
            self.last_cleanup = now;
            let cutoff = now.saturating_sub(minutes * 60_000);
            let preserve = self.on("preserve_current_channel").then(|| self.current.clone()).flatten();
            let mut gone = Vec::new();
            self.log_mut().retain(|rec| {
                // Only what was said in servers goes by age; a DM stays.
                let old = rec.server().is_some() && rec.at < cutoff && preserve.as_deref() != Some(rec.room.as_str());
                if old {
                    gone.push(rec.clone());
                }
                !old
            });
            for rec in gone {
                self.forget_files(&rec);
            }
        }
        let most = self.most();
        let over = self.log().len().saturating_sub(most);
        if over > 0 {
            let gone: Vec<Rec> = self.log_mut().drain(..over).collect();
            for rec in gone {
                self.forget_files(&rec);
            }
        }
        self.mark_dirty();
    }

    /// Lets go of the pictures kept for `rec`.
    fn forget_files(&mut self, rec: &Rec) {
        let keys: Vec<String> = rec.files.iter().filter_map(|file| file.kept.clone()).collect();
        if keys.is_empty() {
            return;
        }
        let mut index: Vec<(String, u64)> = self.host.get("files").unwrap_or_default();
        for key in &keys {
            self.host.remove(key);
        }
        index.retain(|(key, _)| !keys.contains(key));
        self.host.put("files", &index);
    }

    fn rules(&self) -> Rules {
        let ids = |scope: &scope::Picker, people: &people::Picker| Ids {
            servers: scope.scope.servers.iter().map(|named| named.id.clone()).collect(),
            channels: scope.scope.channels.iter().map(|named| named.id.clone()).collect(),
            people: people.people.people.iter().map(|person| person.id.clone()).collect(),
        };
        Rules {
            log_deletes: self.on("log_deletes"),
            log_edits: self.on("log_edits"),
            ignore_bots: self.on("ignore_bots"),
            ignore_webhooks: self.on("ignore_webhooks"),
            ignore_self: self.on("ignore_self"),
            ignore_self_edits: self.on("ignore_self_edits"),
            ignore_muted_servers: self.on("ignore_muted_guilds"),
            ignore_muted_channels: self.on("ignore_muted_channels"),
            always_dms: self.on("always_log_dms"),
            always_current: self.on("always_log_current_channel"),
            cache_from_servers: self.on("cache_messages_from_servers"),
            white: ids(&self.white_scope, &self.white_people),
            black: ids(&self.black_scope, &self.black_people),
        }
    }

    /// Whether the rules leave `subject` out of the log.
    fn ignored(&mut self, subject: &Subject<'_>, now: u64) -> bool {
        if (self.on("ignore_muted_guilds") || self.on("ignore_muted_channels")) && now.saturating_sub(self.muted_at) > 300_000 {
            self.muted_at = now.max(1);
            self.ask_servers();
        }
        let rules = self.rules();
        let world = World { current: self.current.as_deref() };
        should_ignore(&rules, &world, &self.muted, subject)
    }

    /// `servers.list`'s answer: names, icons and what is muted.
    fn servers_answered(&mut self, answer: &HostReturn) -> bool {
        let HostReturn::Ok(Value::Array(servers)) = answer else { return false };
        self.muted = Muted::default();
        for server in servers {
            let Some(id) = server["id"].as_str() else { continue };
            if let Some(name) = server["name"].as_str() {
                self.server_names.insert(id.to_owned(), name.to_owned());
            }
            if let Some(icon) = server["icon"].as_str().filter(|icon| icon.starts_with("https://")) {
                self.server_icons.insert(id.to_owned(), icon.to_owned());
            }
            if server["muted"] == true {
                self.muted.servers.insert(id.to_owned());
            }
            for channel in server["muted_channels"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                self.muted.channels.insert(channel.to_owned());
            }
        }
        true
    }

    /// Asks for the servers: their answer comes with a later batch (it is one
    /// of the account's own calls), or at once where Yapfast has it.
    fn ask_servers(&mut self) {
        if let Some(answer) = self.host.ask(method::SERVERS_LIST, json!({}), "servers") {
            self.servers_answered(&answer);
        }
    }

    /// A server's best name: its own, else one of its channels'.
    fn server_label(&self, id: &str) -> String {
        if let Some(name) = self.server_names.get(id) {
            return name.clone();
        }
        let mut channels: Vec<&RoomInfo> = Vec::new();
        for (room, info) in &self.rooms {
            if kit::text::room_parts(room).is_some_and(|(server, _)| server == id) {
                channels.push(info);
            }
        }
        channels.sort_by(|a, b| a.name.cmp(&b.name));
        match channels.first() {
            Some(first) => format!("Server with #{}", first.name),
            None => format!("Server {id}"),
        }
    }

    /// The rooms the sidebar lists, by id, for the names the window shows.
    fn load_rooms(&mut self) {
        if let Some(HostReturn::Ok(Value::Array(rooms))) = self.host.ask(method::ROOMS_LIST, json!({ "limit": 400 }), "rooms") {
            self.rooms = rooms
                .iter()
                .filter_map(|room| Some((room["id"].as_str()?.to_owned(), RoomInfo { name: room["name"].as_str().unwrap_or_default().to_owned(), dm: room["dm"] == true })))
                .collect();
        }
    }

    fn room_label(&self, room: &str) -> String {
        match self.rooms.get(room) {
            Some(info) if info.dm => format!("{}'s DMs", info.name),
            Some(info) => info.name.clone(),
            None => String::new(),
        }
    }

    /// Where a message was, as Enhanced's Show Where Message Is From says it.
    fn place_of(&self, rec: &Rec) -> String {
        let Some(info) = self.rooms.get(&rec.room) else {
            return rec.server().and_then(|server| self.server_names.get(server)).map(|server| format!("From {server}")).unwrap_or_default();
        };
        if info.dm {
            return format!("From {}'s DMs", info.name);
        }
        match rec.server().and_then(|server| self.server_names.get(server)) {
            Some(server) => format!("From #{} in {server}", info.name),
            None => format!("From #{}", info.name),
        }
    }

    fn clock_offset(&mut self) {
        if let Some(HostReturn::Ok(locale)) = self.host.ask(method::APP_LOCALE, json!({}), "locale") {
            self.offset_minutes = locale["utc_offset_minutes"].as_i64().unwrap_or(0);
        }
    }

    // ---- Remembering what arrives.

    fn remember(&mut self, id: String, said: Said) {
        if !said.author.is_empty() && !said.name.is_empty() && (self.people_seen.len() < 500 || self.people_seen.contains_key(&said.author)) {
            self.people_seen.insert(said.author.clone(), (said.name.clone(), said.avatar.clone()));
        }
        let limit = match self.host.integer("cache_limit").max(0) as usize {
            0 => SEEN_MAX,
            limit => limit.min(SEEN_MAX),
        };
        if self.seen.insert(id.clone(), said).is_none() {
            self.order.push_back(id);
        }
        while self.order.len() > limit {
            if let Some(old) = self.order.pop_front() {
                self.seen.remove(&old);
            }
        }
    }

    /// Whether a message is remembered, and whether by Enhanced's own cache
    /// (a DM, a whitelisted id, or the setting) rather than because its
    /// conversation is one Yapfast has open.
    fn cache_class(&self, said: &Said) -> Option<bool> {
        let (server, _) = kit::text::room_parts(&said.room).unwrap_or(("", ""));
        let server = if server == "@me" { "" } else { server };
        let on = |list: &Vec<Named>, id: &str| !id.is_empty() && list.iter().any(|named| named.id == id);
        let whitelisted = self.white_people.listed(&said.author) || on(&self.white_scope.scope.channels, &said.room) || on(&self.white_scope.scope.servers, server);
        if kit::text::is_dm(&said.room) || self.on("cache_messages_from_servers") || whitelisted {
            Some(true)
        } else if self.current.as_deref() == Some(said.room.as_str()) || self.opened.contains(&said.room) {
            Some(false)
        } else {
            None
        }
    }

    fn handle_create(&mut self, message: &yapfast_pdk::event::MessageView) {
        let mut said = Said::of(message);
        if let Some(strict) = self.cache_class(&said) {
            said.strict = strict;
            self.remember(message.id.clone(), said);
        }
    }

    fn handle_update(&mut self, event: &Event, message: &yapfast_pdk::event::MessageView) {
        let id = message.id.clone();
        let mut now = Said::of(message);
        let known = self.seen.get(&id).cloned();
        let record = self.find(&id).map(|at| self.log()[at].clone());
        let Some(before) = known.clone().or_else(|| record.as_ref().map(said_of_rec)) else {
            if let Some(strict) = self.cache_class(&now) {
                now.strict = strict;
                self.remember(id, now);
            }
            return;
        };
        now.strict = before.strict;
        now.at = before.at;
        // An embed arriving changes a message without changing its words, and
        // Discord marks only a real edit with edited_timestamp (as Vencord's
        // logger checks), so an update without it is not an edit.
        if !message.edited || before.body == now.body || self.hiding.contains(&id) {
            if known.is_some() {
                // Without edited_timestamp the words are the ones it had.
                if !message.edited {
                    now.body = before.body.clone();
                }
                self.remember(id, now);
            }
            return;
        }
        let subject = Subject {
            room: &before.room,
            author: &before.author,
            own: before.own || event.is_own(),
            bot: before.bot,
            webhook: before.webhook,
            ghost: false,
            from_cache: before.strict,
            edit: true,
        };
        let at = event.at();
        let ignored = self.ignored(&subject, at);
        if known.is_some() || record.is_some() {
            self.remember(id.clone(), now.clone());
        }
        if ignored || !self.on("save_messages") {
            return;
        }
        let edit = Edit { at, body: before.body.clone() };
        let mut rec = record.unwrap_or_else(|| Rec::of(&id, &before, Status::Edited));
        rec.edits.push(edit);
        rec.body = now.body.clone();
        rec.name = now.name.clone();
        self.upsert(rec);
        self.trim_and_save(at);
        kit::redecorate();
    }

    fn handle_delete(&mut self, event: &Event) {
        let payload = event.payload();
        let Some(id) = payload["id"].as_str().map(str::to_owned) else { return };
        let loaded = yapfast_pdk::json::from_value::<yapfast_pdk::event::MessageView>(payload["message"].clone()).ok().map(|message| Said::of(&message));
        let from_cache = loaded.is_none();
        let record = self.find(&id).map(|at| self.log()[at].clone());
        let strict = self.seen.get(&id).is_some_and(|said| said.strict);
        let said = loaded.or_else(|| self.seen.get(&id).cloned()).or_else(|| record.as_ref().map(said_of_rec));
        self.seen.remove(&id);
        let Some(mut said) = said else { return };
        said.strict = strict;
        if self.hiding.remove(&id) {
            self.hidden.insert(id);
            kit::redecorate();
            return;
        }
        let ghost = said.mentions_me;
        let subject = Subject {
            room: &said.room,
            author: &said.author,
            own: said.own,
            bot: said.bot,
            webhook: said.webhook,
            ghost,
            from_cache: from_cache && strict,
            edit: false,
        };
        let at = event.at();
        if self.ignored(&subject, at) || !self.on("save_messages") {
            // Yapfast keeps the row of what is deleted; a message the rules
            // leave out is hidden again.
            self.hidden.insert(id);
            kit::redecorate();
            return;
        }
        let status = if ghost { Status::Ghost } else { Status::Deleted };
        let mut rec = record.unwrap_or_else(|| Rec::of(&id, &said, status));
        rec.status = status;
        rec.deleted_at = at;
        if !said.body.is_empty() || rec.body.is_empty() {
            rec.body = said.body.clone();
        }
        rec.mentions_me = ghost;
        if rec.files.is_empty() {
            rec.files = said.files.iter().map(|file| FileRef { media: String::new(), ..file.clone() }).collect();
        }
        if status == Status::Deleted && self.on("save_images") {
            self.keep_files(&id, &said, &mut rec);
        }
        self.upsert(rec);
        self.trim_and_save(at);
        if ghost && self.on("notify_ghost_pings") {
            kit::post(method::NOTIFY_SEND, json!({ "text": format!("Ghost ping: {} deleted a message that mentioned you: {}", said.name, ui::clip(&model::plain_words(&said.body), 200)), "room": said.room }));
        }
        self.banner();
        kit::redecorate();
        if self.window_open {
            self.draw_log();
        }
    }

    /// Keeps the pictures a deleted message had, as Save Images asks: each up to
    /// the size set and of a kind Attachment File Extensions lists, the oldest
    /// going first once the kept ones weigh more than the store can spare.
    fn keep_files(&mut self, id: &str, said: &Said, rec: &mut Rec) {
        let most = self.host.integer("attachment_size_limit_kb").clamp(1, 700) as u64 * 1024;
        let wanted: Vec<String> = self.host.string("attachment_file_extensions").split(',').map(|ext| ext.trim().trim_start_matches('.').to_lowercase()).filter(|ext| !ext.is_empty()).collect();
        let mut index: Vec<(String, u64)> = self.host.get("files").unwrap_or_default();
        for (number, file) in said.files.iter().enumerate() {
            let ext = file.name.rsplit_once('.').map(|(_, ext)| ext.to_lowercase()).unwrap_or_default();
            if (!wanted.is_empty() && !wanted.contains(&ext)) || file.bytes > most || file.media.is_empty() {
                continue;
            }
            let Some(HostReturn::Ok(got)) = self.host.ask(method::MEDIA_GET, json!({ "url": file.media }), "media") else { continue };
            let bytes = got["bytes"].as_u64().unwrap_or(u64::MAX);
            if bytes > most || got["bytes_base64"].as_str().is_none() {
                continue;
            }
            let key = format!("file:{id}:{number}");
            self.host.put(&key, &json!({ "name": file.name, "bytes_base64": got["bytes_base64"] }));
            index.push((key.clone(), bytes));
            if let Some(slot) = rec.files.get_mut(number) {
                slot.kept = Some(key);
            }
        }
        while index.iter().map(|(_, bytes)| bytes).sum::<u64>() > FILES_BYTES && !index.is_empty() {
            let (old, _) = index.remove(0);
            self.host.remove(&old);
            for other in self.log_mut().iter_mut() {
                for file in &mut other.files {
                    if file.kept.as_deref() == Some(old.as_str()) {
                        file.kept = None;
                    }
                }
            }
            for file in &mut rec.files {
                if file.kept.as_deref() == Some(old.as_str()) {
                    file.kept = None;
                }
            }
        }
        self.host.put("files", &index);
    }
}

/// What a record remembers, as a message seen.
fn said_of_rec(rec: &Rec) -> Said {
    Said {
        room: rec.room.clone(),
        author: rec.author.clone(),
        name: rec.name.clone(),
        username: rec.username.clone(),
        avatar: rec.avatar.clone(),
        body: rec.body.clone(),
        at: rec.at,
        bot: rec.bot,
        webhook: rec.webhook,
        own: false,
        mentions_me: rec.mentions_me,
        files: rec.files.clone(),
        strict: false,
    }
}

// ---- The log window.

impl Logger {
    fn page_size(&self) -> usize {
        self.host.integer("messages_to_display_at_once").clamp(1, 1000) as usize
    }

    fn open_log(&mut self, filter: &str) {
        self.filter = filter.to_owned();
        self.tab = Status::Deleted;
        self.offset = 0;
        self.selected = None;
        self.window_open = true;
        self.load_rooms();
        self.clock_offset();
        self.draw_log();
    }

    fn draw_log(&mut self) {
        let drawn = {
            let places = Places { rooms: &self.rooms, servers: &self.server_names };
            let place = |rec: &Rec| self.place_of(rec);
            let avatar = |person: &str| self.people_seen.get(person).map(|(_, avatar)| avatar.clone()).unwrap_or_default();
            let view = view::View {
                tab: self.tab,
                filter: &self.filter,
                newest: self.on("sort_newest"),
                offset: self.offset,
                page: self.page_size(),
                selected: self.selected.as_deref(),
                where_from: self.on("show_where_message_is_from"),
                offset_minutes: self.offset_minutes,
                names: &places,
                place: &place,
                avatar: &avatar,
            };
            view::draw(self.log(), &view)
        };
        self.drawn = drawn.ids;
        ui::dialog(drawn.tree);
    }

    fn rec_at(&self, row: &str) -> Option<Rec> {
        let index: usize = row.parse().ok()?;
        let id = self.drawn.get(index)?;
        self.log().iter().find(|rec| &rec.id == id).cloned()
    }

    /// Removes the records `gone` says, and the pictures kept for them.
    fn remove_where(&mut self, gone: impl Fn(&Rec) -> bool) -> usize {
        let mut taken = Vec::new();
        self.log_mut().retain(|rec| {
            let go = gone(rec);
            if go {
                taken.push(rec.clone());
            }
            !go
        });
        let count = taken.len();
        for rec in taken {
            self.hidden.remove(&rec.id);
            self.forget_files(&rec);
        }
        if count > 0 {
            self.mark_dirty();
        }
        count
    }

    fn clear_all(&mut self) {
        let keys: Vec<(String, u64)> = self.host.get("files").unwrap_or_default();
        for (key, _) in keys {
            self.host.remove(&key);
        }
        self.host.remove("files");
        for index in 0..self.written.len() {
            self.host.remove(&format!("logs.{index}"));
        }
        self.host.remove("logs.n");
        self.written.clear();
        self.save_due = false;
        self.log = Some(Vec::new());
        self.hidden.clear();
        self.cleared.clear();
    }

    fn ask_clear(&mut self, what: Clear) {
        let body = match &what {
            Clear::Visible(ids) => format!("Are you sure you want to clear {} logs", ids.len()),
            Clear::All => "Are you sure you want to clear all the logs".to_owned(),
            Clear::Page => "Are you sure you want to clear all logs?".to_owned(),
            Clear::Room(room) => {
                let name = self.room_label(room);
                format!("Are you sure you want to clear the log of {}?", if name.is_empty() { "this conversation".to_owned() } else { name })
            }
        };
        self.clearing = Some(what);
        ui::dialog(view::confirm(&body));
    }

    fn clear_confirmed(&mut self) {
        let Some(what) = self.clearing.take() else { return };
        match what {
            Clear::Visible(ids) => {
                self.remove_where(|rec| ids.contains(&rec.id));
                kit::redecorate();
                self.draw_log();
            }
            Clear::All => {
                self.clear_all();
                kit::redecorate();
                self.draw_log();
            }
            Clear::Page => {
                self.clear_all();
                kit::redecorate();
                ui::clear_slot("dialog");
                ui::toast_icon("Cleared message log database and cache.", "trash");
            }
            Clear::Room(room) => {
                let count = self.remove_where(|rec| rec.room == room);
                kit::redecorate();
                ui::clear_slot("dialog");
                ui::toast_icon(&format!("Cleared {count} logs"), "trash");
            }
        }
        self.banner();
    }

    fn window_input(&mut self, id: &str, value: &str) {
        match id {
            "tab" => {
                self.tab = Status::of_tab(value);
                self.offset = 0;
                self.selected = None;
            }
            "filter" => {
                self.filter = value.to_owned();
                self.offset = 0;
                self.selected = None;
            }
            "sort" => {
                let newest = !self.on("sort_newest");
                self.host.set("sort_newest", newest);
                self.offset = 0;
            }
            "more" => self.offset += self.drawn.len().max(1),
            "previous" => self.offset = self.offset.saturating_sub(self.page_size()),
            "import" => return self.start_import(),
            "clear.visible" => {
                let ids = self.drawn.clone();
                return self.ask_clear(Clear::Visible(ids));
            }
            "clear.all" => return self.ask_clear(Clear::All),
            "clear.confirm" => return self.clear_confirmed(),
            "clear.cancel" => {
                if matches!(self.clearing.take(), Some(Clear::Page | Clear::Room(_))) {
                    ui::clear_slot("dialog");
                } else {
                    self.draw_log();
                }
                return;
            }
            _ => {
                if let Some(row) = id.strip_prefix("row.") {
                    let Some(rec) = self.rec_at(row) else { return };
                    self.selected = if self.selected.as_deref() == Some(rec.id.as_str()) { None } else { Some(rec.id) };
                } else if let Some(rest) = id.strip_prefix("save.") {
                    return self.save_file(rest);
                } else if let Some(rest) = id.strip_prefix("act.") {
                    return self.act(rest, value);
                } else if let Some(part) = id.strip_prefix("export.part.") {
                    return self.save_part(part);
                } else {
                    return;
                }
            }
        }
        self.draw_log();
    }

    fn save_file(&mut self, rest: &str) {
        let mut parts = rest.split('.');
        let (Some(row), Some(number)) = (parts.next(), parts.next().and_then(|n| n.parse::<usize>().ok())) else { return };
        let Some(rec) = self.rec_at(row) else { return };
        let Some(Some(key)) = rec.files.get(number).map(|file| file.kept.clone()) else { return };
        if let Some(file) = self.host.get::<Value>(&key) {
            kit::post(method::FILES_SAVE, json!({ "name": file["name"], "bytes_base64": file["bytes_base64"] }));
        }
    }

    /// One of the chosen message's actions: Enhanced's per-message menu.
    fn act(&mut self, rest: &str, value: &str) {
        let Some((what, row)) = rest.split_once('.') else { return };
        let Some(rec) = self.rec_at(row) else { return };
        match what {
            "jump" => {
                match self.host.ask(method::MESSAGES_JUMP_TO, json!({ "room": rec.room, "message": rec.id }), "jump") {
                    Some(HostReturn::Denied { .. } | HostReturn::Error { .. }) => ui::toast("Couldn't jump to that message"),
                    _ => ui::clear_slot("dialog"),
                }
                self.window_open = false;
            }
            "profile" => {
                ui::clear_slot("dialog");
                self.window_open = false;
                ui::open_profile(&rec.author, rec.server());
            }
            "copy" => {
                let text = match value {
                    "Content" => rec.body.clone(),
                    "User ID" => rec.author.clone(),
                    "Message ID" => view::message_id(&rec).to_owned(),
                    "Channel ID" => rec.channel().to_owned(),
                    "Server ID" => rec.server().unwrap_or_default().to_owned(),
                    _ => return,
                };
                if text.is_empty() {
                    return ui::toast("Nothing to copy");
                }
                match yapfast_pdk::clipboard::write(&text) {
                    Ok(()) => ui::toast_icon("Copied to clipboard", "check"),
                    Err(_) => ui::toast("Couldn't copy that"),
                }
            }
            "delete" => {
                self.selected = None;
                self.window_open = true;
                self.remove_message(&rec.id, true);
            }
            _ => {}
        }
    }
}

// ---- Export and import.

impl Logger {
    /// The log as the saves it takes: each one's text and how many logs it holds.
    fn save_parts(&self) -> (Vec<(String, usize)>, &'static str) {
        if self.host.string("export_format") == "text" {
            let mut parts = Vec::new();
            let (mut text, mut count) = (String::new(), 0);
            for rec in self.log() {
                let line = model::line(rec, self.offset_minutes);
                if count > 0 && text.len() + line.len() + 1 > SAVE_BYTES {
                    parts.push((std::mem::take(&mut text), count));
                    count = 0;
                }
                text.push_str(&line);
                text.push('\n');
                count += 1;
            }
            parts.push((text, count));
            (parts, "txt")
        } else {
            (export_parts(self.log()), "json")
        }
    }

    fn part_name(index: usize, of: usize, ext: &str) -> String {
        if of > 1 { format!("message-logger-logs-idb-{}.{ext}", index + 1) } else { format!("message-logger-logs-idb.{ext}") }
    }

    fn export(&mut self) {
        self.clock_offset();
        if self.log().is_empty() {
            return ui::toast("There are no logs to export");
        }
        let (parts, ext) = self.save_parts();
        if parts.len() == 1 {
            let (text, count) = &parts[0];
            self.exporting = true;
            self.host.ask(method::FILES_SAVE, json!({ "name": Self::part_name(0, 1, ext), "text": text }), &format!("export.saved.{count}"));
            return;
        }
        let rows = parts.iter().enumerate().map(|(index, (_, count))| {
            ui::row([ui::list_row("", &format!("Part {} of {}", index + 1, parts.len()), &format!("{count} logs"), false, [ui::secondary(&format!("export.part.{index}"), "Save")])])
        });
        let mut all = vec![ui::row([ui::title("Export logs")]), ui::row([ui::muted(&format!("The log is more than one file holds (a save takes 768 KiB), so it goes in {} files.", parts.len()))])];
        all.extend(rows);
        ui::dialog(ui::tree(all));
    }

    fn save_part(&mut self, part: &str) {
        let Ok(index) = part.parse::<usize>() else { return };
        let (parts, ext) = self.save_parts();
        let Some((text, count)) = parts.get(index) else { return };
        self.host.ask(method::FILES_SAVE, json!({ "name": Self::part_name(index, parts.len(), ext), "text": text }), &format!("export.saved.{count}"));
    }

    fn start_import(&mut self) {
        if let Some(answer) = self.host.ask(method::FILES_OPEN, json!({ "title": "Import logs", "extensions": ["json"] }), "import.opened") {
            self.import_reply("import.opened", &answer);
        }
    }

    fn import_reply(&mut self, tag: &str, answer: &HostReturn) {
        let value = match answer {
            HostReturn::Ok(value) => value.clone(),
            HostReturn::Pending { .. } => return,
            HostReturn::Denied { reason } | HostReturn::Error { message: reason } => {
                self.reading = None;
                return ui::toast(&format!("Couldn't import the logs: {reason}"));
            }
            _ => {
                self.reading = None;
                return ui::toast("Couldn't import the logs: this Yapfast can't open files for plugins");
            }
        };
        if tag == "import.opened" {
            if value["opened"] != true {
                return;
            }
            let Some(body) = value["body"].as_u64() else { return };
            if value["bytes"].as_u64().unwrap_or(0) > IMPORT_MOST {
                kit::post(method::HTTP_RELEASE, json!({ "body": body }));
                return ui::toast(&format!("That file is more than {} MB, which is the most an import reads", IMPORT_MOST >> 20));
            }
            self.reading = Some(Reading { body, offset: 0, splitter: split::Splitter::default(), found: Vec::new(), skipped: 0 });
            return self.read_more();
        }
        if self.import_chunk(&value) {
            self.read_more();
        }
    }

    /// Reads the file in pieces while Yapfast answers at once; a piece that comes
    /// later is handled where it arrives.
    fn read_more(&mut self) {
        while let Some(reading) = self.reading.as_ref() {
            let payload = json!({ "body": reading.body, "offset": reading.offset, "length": 512 * 1024 });
            match self.host.ask(method::HTTP_READ, payload, "import.read") {
                Some(HostReturn::Ok(value)) => {
                    if !self.import_chunk(&value) {
                        return;
                    }
                }
                Some(HostReturn::Pending { .. }) | None => return,
                Some(_) => {
                    self.reading = None;
                    return ui::toast("Couldn't read the file");
                }
            }
        }
    }

    /// One piece of the file. Whether to read the next.
    fn import_chunk(&mut self, value: &Value) -> bool {
        let Some(reading) = self.reading.as_mut() else { return false };
        let piece = value["data_base64"].as_str().and_then(yapfast_pdk::wire::base64::decode).unwrap_or_default();
        reading.offset += piece.len() as u64;
        for text in reading.splitter.feed(&piece) {
            match yapfast_pdk::json::from_slice::<Value>(&text).ok().and_then(|entry| model::from_equicord(&entry)) {
                Some(rec) => reading.found.push(rec),
                None => reading.skipped += 1,
            }
        }
        if reading.found.len() > MOST_KEPT * 2 {
            reading.found.sort_by_key(|rec| rec.at);
            let over = reading.found.len() - MOST_KEPT;
            reading.found.drain(..over);
        }
        if value["eof"] == true || piece.is_empty() {
            self.finish_import();
            return false;
        }
        true
    }

    fn finish_import(&mut self) {
        let Some(reading) = self.reading.take() else { return };
        kit::post(method::HTTP_RELEASE, json!({ "body": reading.body }));
        let known: HashSet<String> = self.log().iter().map(|rec| rec.id.clone()).collect();
        let mut added = 0;
        for rec in reading.found {
            if known.contains(&rec.id) {
                continue;
            }
            self.log_mut().push(rec);
            added += 1;
        }
        // The same message twice in one file counts once.
        let mut ids = HashSet::new();
        let before = self.log().len();
        self.log_mut().retain(|rec| ids.insert(rec.id.clone()));
        added -= before - self.log().len();
        self.log_mut().sort_by(|a, b| a.at.cmp(&b.at).then_with(|| a.id.cmp(&b.id)));
        if added == 0 {
            return ui::toast("No messages found in log file");
        }
        self.trim_and_save(0);
        kit::redecorate();
        ui::toast_icon(&format!("Successfully imported {added} logs"), "check");
        if self.window_open {
            self.draw_log();
        }
    }
}

// ---- The settings page, the menus, the banner.

/// Which kind of thing a menu row lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Server,
    Channel,
    User,
}

impl Kind {
    fn word(self) -> &'static str {
        match self {
            Kind::Server => "Server",
            Kind::Channel => "Channel",
            Kind::User => "User",
        }
    }
}

/// A message as a menu names it.
struct Msg {
    id: String,
    room: String,
    author: String,
    name: String,
    avatar: String,
}

impl Logger {
    fn feed_people(&mut self) {
        let fresh: Vec<(String, (String, String))> = self.people_seen.iter().filter(|(id, _)| !self.fed.contains(*id)).map(|(id, who)| (id.clone(), who.clone())).collect();
        for (id, (name, avatar)) in fresh {
            self.white_people.seen(&id, &name, &avatar);
            self.black_people.seen(&id, &name, &avatar);
            self.fed.insert(id);
        }
    }

    fn refresh_pickers(&mut self) {
        self.feed_people();
        self.white_scope.refresh(&mut self.host);
        self.black_scope.refresh(&mut self.host);
        self.white_people.refresh(&mut self.host);
        self.black_people.refresh(&mut self.host);
    }

    fn draw_page(&mut self) {
        let list = |title: &str, note: &str, groups: [&Vec<Value>; 2]| {
            let mut rows = vec![ui::row([ui::caption(title)]), ui::row([ui::muted(note)])];
            rows.extend(groups.iter().flat_map(|group| group.iter().cloned()));
            rows
        };
        let mut white = [self.white_scope.rows(""), self.white_people.rows("")];
        let mut black = [self.black_scope.rows(""), self.black_people.rows("")];
        let build = |white: &[Vec<Value>; 2], black: &[Vec<Value>; 2]| {
            let mut rows = vec![ui::row([ui::muted("Message Logger does much of the same: running both logs every message twice. Use one of them.")])];
            rows.extend(form::sections(&[SECTIONS[0], SECTIONS[1]]));
            rows.extend(list("Whitelist", "Always logged, ahead of every ignore rule below. A user outranks a channel, a channel a server.", [&white[0], &white[1]]));
            rows.extend(list("Blacklist", "Never logged, unless a whitelist on a higher level keeps it.", [&black[0], &black[1]]));
            rows.extend(form::sections(&[SECTIONS[2], SECTIONS[3]]));
            rows.push(ui::row([ui::caption("Logs")]));
            rows.push(ui::end_buttons([ui::secondary("export", "Export logs"), ui::secondary("import", "Import logs"), ui::danger("clear", "Clear logs"), ui::primary("open", "Open logs")]));
            rows
        };
        let mut rows = build(&white, &black);
        // The page holds 256 rows and cells: a very long list is cut to fit.
        while view::nodes(&ui::tree(rows.clone())) > 250 {
            let groups: [&mut Vec<Value>; 4] = {
                let [w0, w1] = &mut white;
                let [b0, b1] = &mut black;
                [w0, w1, b0, b1]
            };
            let Some(longest) = groups.into_iter().max_by_key(|group| group.iter().map(view::nodes).sum::<usize>()) else { break };
            if longest.len() <= 3 {
                break;
            }
            let cut = longest.len() - 3;
            longest.drain(2..cut.max(3));
            longest.insert(2, ui::row([ui::muted("More entries are not listed: the page holds only so many rows.")]));
            rows = build(&white, &black);
        }
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn page_input(&mut self, id: &str, value: &str) {
        match id {
            "#opened" => {
                self.refresh_pickers();
                self.muted_at = 0;
                return self.draw_page();
            }
            "open" => return self.open_log(""),
            "export" => return self.export(),
            "import" => return self.start_import(),
            "clear" => return self.ask_clear(Clear::Page),
            _ => {}
        }
        let changed = self.white_scope.input(&mut self.host, id, value)
            | self.black_scope.input(&mut self.host, id, value)
            | self.white_people.input(&mut self.host, id, value)
            | self.black_people.input(&mut self.host, id, value);
        let redraw = [self.white_scope.take_redraw(), self.black_scope.take_redraw(), self.white_people.take_redraw(), self.black_people.take_redraw()].contains(&true);
        if changed || redraw {
            self.draw_page();
        }
    }

    /// How kept deleted messages look: Yapfast's `messages.retain_style`.
    fn apply_look(&mut self) {
        let overlay = self.host.string("delete_style") == "overlay";
        kit::post(
            "messages.retain_style",
            json!({ "red_text": !overlay, "red_ground": overlay, "strike": self.on("strike_deleted"), "faded": self.on("fade_deleted"), "tag": self.on("deleted_tag") }),
        );
    }

    /// Collapse Deleted: a strip over the conversation says how many deleted
    /// messages are folded away, and opens them.
    fn banner(&mut self) {
        let Some(room) = self.current.clone().filter(|_| self.on("collapse_deleted")) else { return ui::clear_slot("banner") };
        let count = self.log().iter().filter(|rec| rec.room == room && rec.status != Status::Edited && !self.hidden.contains(&rec.id)).count();
        if count == 0 {
            return ui::clear_slot("banner");
        }
        let open = self.expanded.contains(&room);
        let words = format!("{count} deleted message{} {}", if count == 1 { "" } else { "s" }, if open { "shown" } else { "collapsed" });
        ui::set_slot(
            "banner",
            ui::tree([ui::row([
                ui::with_icon(ui::text(&words), "trash"),
                ui::small(ui::secondary("banner.toggle", if open { "Hide" } else { "Show" })),
                ui::small(ui::ghost("banner.logs", "Open logs")),
            ])]),
        );
    }

    /// What a menu row is about, when it names a message.
    fn message_info(&mut self, target: &str) -> Option<Msg> {
        let id = target.to_owned();
        if let Some(said) = self.seen.get(&id) {
            return Some(Msg { id, room: said.room.clone(), author: said.author.clone(), name: said.name.clone(), avatar: said.avatar.clone() });
        }
        if let Some(at) = self.find(&id) {
            let rec = &self.log()[at];
            return Some(Msg { id, room: rec.room.clone(), author: rec.author.clone(), name: rec.name.clone(), avatar: rec.avatar.clone() });
        }
        let room = self.current.clone()?;
        let Some(HostReturn::Ok(found)) = self.host.ask(method::MESSAGES_GET, json!({ "room": room, "message": id }), "message") else { return None };
        let message: yapfast_pdk::event::MessageView = yapfast_pdk::json::from_value(found).ok()?;
        let said = Said::of(&message);
        Some(Msg { id, room: message.room, author: said.author, name: said.name, avatar: said.avatar })
    }

    /// The name and icon a list shows for what a menu named.
    fn named_for(&mut self, kind: Kind, id: &str, who: Option<&Msg>) -> Named {
        self.load_rooms();
        if self.server_names.is_empty() {
            self.ask_servers();
        }
        match kind {
            Kind::Server => Named { id: id.to_owned(), name: self.server_label(id), icon: self.server_icons.get(id).cloned().unwrap_or_default() },
            Kind::Channel => {
                let info = self.rooms.get(id).cloned();
                let (server, _) = kit::text::room_parts(id).unwrap_or(("", ""));
                let name = match info {
                    Some(info) if info.dm => info.name,
                    Some(info) => match self.server_names.get(server) {
                        Some(name) => format!("#{} \u{b7} {name}", info.name),
                        None => format!("#{}", info.name),
                    },
                    None => id.to_owned(),
                };
                Named { id: id.to_owned(), name, icon: self.server_icons.get(server).cloned().unwrap_or_default() }
            }
            Kind::User => Named { id: id.to_owned(), name: who.map(|who| who.name.clone()).unwrap_or_default(), icon: who.map(|who| who.avatar.clone()).unwrap_or_default() },
        }
    }

    /// Enhanced's Blacklist / Whitelist rows: the id goes on that list and
    /// off the other; on that list already, it comes off.
    fn toggle_list(&mut self, white: bool, kind: Kind, id: &str, who: Option<&Msg>) {
        if id.is_empty() {
            return;
        }
        let named = self.named_for(kind, id, who);
        let (target_scope, other_scope, target_people, other_people) =
            if white { (&mut self.white_scope, &mut self.black_scope, &mut self.white_people, &mut self.black_people) } else { (&mut self.black_scope, &mut self.white_scope, &mut self.black_people, &mut self.white_people) };
        let listed = match kind {
            Kind::User => target_people.listed(id),
            Kind::Server => target_scope.scope.servers.iter().any(|entry| entry.id == id),
            Kind::Channel => target_scope.scope.channels.iter().any(|entry| entry.id == id),
        };
        let was_other = match kind {
            Kind::User => other_people.listed(id),
            Kind::Server => other_scope.scope.servers.iter().any(|entry| entry.id == id),
            Kind::Channel => other_scope.scope.channels.iter().any(|entry| entry.id == id),
        };
        match kind {
            Kind::User => {
                if listed {
                    target_people.remove(&mut self.host, id);
                } else {
                    other_people.remove(&mut self.host, id);
                    target_people.add_from_menu(&mut self.host, id, &named.name);
                }
            }
            Kind::Server | Kind::Channel => {
                fn pick(kind: Kind, scope: &mut scope::Picker) -> &mut Vec<Named> {
                    match kind {
                        Kind::Server => &mut scope.scope.servers,
                        _ => &mut scope.scope.channels,
                    }
                }
                if listed {
                    pick(kind, target_scope).retain(|entry| entry.id != id);
                } else {
                    pick(kind, other_scope).retain(|entry| entry.id != id);
                    pick(kind, target_scope).push(named);
                }
                self.host.put(target_scope.name(), &target_scope.scope);
                self.host.put(other_scope.name(), &other_scope.scope);
            }
        }
        let list = if white { "whitelist" } else { "blacklist" };
        let opposite = if white { "blacklist" } else { "whitelist" };
        let words = if listed {
            format!("Removed the {} from the {list}", kind.word().to_lowercase())
        } else if was_other {
            format!("Moved the {} from the {opposite} to the {list}", kind.word().to_lowercase())
        } else {
            format!("Put the {} on the {list}", kind.word().to_lowercase())
        };
        ui::toast(&words);
        self.draw_page();
    }

    fn remove_message(&mut self, target: &str, permanent: bool) {
        let id = target.to_owned();
        let Some(at) = self.find(&id) else { return ui::toast("Nothing was logged for that message") };
        let deleted = self.log()[at].status != Status::Edited;
        if permanent || self.on("permanently_remove_log_by_default") {
            self.remove_where(|rec| rec.id == id);
            if deleted {
                self.hidden.insert(id);
            }
        } else if deleted {
            self.hidden.insert(id);
        } else {
            self.cleared.insert(id);
        }
        kit::redecorate();
        self.banner();
        if self.window_open {
            self.draw_log();
        }
    }

    /// Enhanced's Delete message (hide from message loggers): the message is
    /// edited to the replacement words first, so a logger that kept the last
    /// version kept those, and then deleted.
    fn hide_from_loggers(&mut self, target: &str) {
        let Some(msg) = self.message_info(target) else { return ui::toast("Couldn't find that message") };
        let replacement = self.host.string("hide_message_replacement");
        let replacement = if replacement.trim().is_empty() { "redacted eh".to_owned() } else { replacement };
        self.hiding.insert(msg.id.clone());
        let edited = self.host.ask(method::MESSAGES_EDIT, json!({ "room": msg.room, "message": msg.id, "body": replacement }), "hide.edit");
        if matches!(edited, Some(HostReturn::Denied { .. } | HostReturn::Error { .. } | HostReturn::Unsupported)) {
            self.hiding.remove(&msg.id);
            return ui::toast("Couldn't change the message, so it was left alone");
        }
        let deleted = self.host.ask(method::MESSAGES_DELETE, json!({ "room": msg.room, "message": msg.id }), "hide.delete");
        if matches!(deleted, Some(HostReturn::Denied { .. } | HostReturn::Error { .. } | HostReturn::Unsupported)) {
            self.hiding.remove(&msg.id);
            ui::toast("Couldn't delete the message");
        }
    }

    fn menu(&mut self, action: &str, target: &str) {
        match action {
            "open-logs" => self.open_log(""),
            "history" => {
                let id = target.to_owned();
                let versions: Vec<String> = self.find(&id).map(|at| self.log()[at].edits.iter().map(|edit| edit.body.clone()).collect()).unwrap_or_default();
                let now = self.seen.get(&id).map(|said| said.body.clone()).or_else(|| self.find(&id).map(|at| self.log()[at].body.clone()));
                ui::dialog(view::history(&versions, now.as_deref()));
            }
            "m_remove_temp" => self.remove_message(target, false),
            "m_remove_perm" => self.remove_message(target, true),
            "m_hide" => self.hide_from_loggers(target),
            "m_open_channel" | "m_open_user" | "m_black_channel" | "m_white_channel" | "m_black_user" | "m_white_user" => {
                let Some(msg) = self.message_info(target) else { return ui::toast("Couldn't find that message") };
                match action {
                    "m_open_channel" => self.open_log(&format!("channel:{}", msg.room)),
                    "m_open_user" => self.open_log(&format!("user:{}", msg.author)),
                    "m_black_channel" => self.toggle_list(false, Kind::Channel, &msg.room, Some(&msg)),
                    "m_white_channel" => self.toggle_list(true, Kind::Channel, &msg.room, Some(&msg)),
                    "m_black_user" => self.toggle_list(false, Kind::User, &msg.author, Some(&msg)),
                    _ => self.toggle_list(true, Kind::User, &msg.author, Some(&msg)),
                }
            }
            "c_open" => self.open_log(&format!("channel:{target}")),
            "c_black" => self.toggle_list(false, Kind::Channel, target, None),
            "c_white" => self.toggle_list(true, Kind::Channel, target, None),
            "c_clear" => self.ask_clear(Clear::Room(target.to_owned())),
            "s_open" => self.open_log(&format!("server:{}", server_id(target))),
            "s_black" => self.toggle_list(false, Kind::Server, server_id(target), None),
            "s_white" => self.toggle_list(true, Kind::Server, server_id(target), None),
            "u_open" => self.open_log(&format!("user:{target}")),
            "u_black" => self.toggle_list(false, Kind::User, target, None),
            "u_white" => self.toggle_list(true, Kind::User, target, None),
            _ => {}
        }
    }

    /// What a decoration says of a message that was edited: its earlier
    /// versions, as Inline Edits says.
    fn edits_decoration(&self, rec: &Rec, now: &str) -> Option<Value> {
        let mode = self.host.string("inline_edits");
        if mode == "menu" || rec.edits.is_empty() {
            return None;
        }
        let shown = self.host.integer("max_edits").clamp(1, 50) as usize;
        let start = rec.edits.len().saturating_sub(shown);
        let readable: Vec<String> = rec.edits[start..].iter().map(|edit| model::plain_words(&edit.body)).collect();
        let versions: Vec<&str> = readable.iter().map(String::as_str).collect();
        let times: Vec<u64> = rec.edits.iter().map(|edit| edit.at).collect();
        let now_words = model::plain_words(if now.is_empty() { rec.body.as_str() } else { now });
        let now = now_words.as_str();
        let diffs = self.on("show_edit_diffs");
        let separated = diffs && self.on("separated_diffs");
        // One row for each version, or two when the diff is separated.
        let lines = |versions: &[&str]| -> Vec<Value> {
            let mut rows = Vec::new();
            for (index, body) in versions.iter().enumerate() {
                let next = versions.get(index + 1).copied().unwrap_or(now);
                if diffs {
                    let parts = diff::diff(body, next);
                    if separated {
                        rows.push(diff::row(&parts, diff::View::Original));
                    } else {
                        rows.push(diff::row(&parts, diff::View::Both));
                    }
                } else {
                    let line = ui::muted(&format!("{body} (edited)"));
                    rows.push(ui::row([match times.get(start + index) {
                        Some(at) => ui::tip(line, &format!("Edited {}", time::local_text(*at, self.offset_minutes))),
                        None => line,
                    }]));
                }
            }
            rows
        };
        match mode.as_str() {
            "line" => {
                let last = versions.last()?;
                Decoration::annotation(format!("Before the edit: {last}"), "muted").into_answer()
            }
            "card" => {
                let mut rows = vec![ui::row([ui::caption("Earlier versions")])];
                rows.extend(lines(&versions));
                Decoration::card(ui::tree(rows)).into_answer()
            }
            _ => Decoration::card(ui::tree(lines(&versions))).into_answer(),
        }
    }
}

impl Decorate for Logger {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        let id = request.message.clone();
        if self.hidden.contains(&id) {
            return Decoration { hide: true, ..Decoration::default() }.into_answer();
        }
        let at = self.find(&id)?;
        let rec = &self.log()[at];
        if rec.status != Status::Edited && self.on("collapse_deleted") && !self.expanded.contains(&rec.room) {
            return Decoration { hide: true, ..Decoration::default() }.into_answer();
        }
        if self.cleared.contains(&id) {
            return None;
        }
        self.edits_decoration(rec, &request.body)
    }
}

// ---- The plugin.

impl Plugin for Logger {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        self.log = self.load_log();
        self.white_scope.load(&self.host);
        self.black_scope.load(&self.host);
        self.white_people.load(&self.host);
        self.black_people.load(&self.host);
        self.apply_look();
        self.clock_offset();
        self.ask_servers();
        self.draw_page();
        self.banner();
        Ok(())
    }

    fn deactivate(&mut self, _ctx: &Context<'_>) -> Result<Option<String>> {
        if self.save_due {
            self.flush();
        }
        Ok(None)
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag == "save" {
            self.flush();
        }
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let mut redraw = false;
        for (tag, answer) in &answers.replies {
            match tag.as_str() {
                "servers" => redraw |= self.servers_answered(answer),
                "import.opened" | "import.read" => self.import_reply(tag, answer),
                tag if tag.starts_with("export.saved.") => {
                    if let HostReturn::Ok(done) = answer
                        && done["saved"] == true
                    {
                        let count = tag.trim_start_matches("export.saved.");
                        ui::toast(&format!("Successfully exported {count} logs"));
                    }
                }
                tag => {
                    redraw |= self.white_scope.answered(tag, answer)
                        | self.black_scope.answered(tag, answer)
                        | self.white_people.answered(tag, answer)
                        | self.black_people.answered(tag, answer);
                }
            }
        }
        for key in &answers.settings {
            match key.as_str() {
                "delete_style" | "strike_deleted" | "fade_deleted" | "deleted_tag" => self.apply_look(),
                "collapse_deleted" => {
                    self.banner();
                    kit::redecorate();
                }
                "inline_edits" | "max_edits" | "show_edit_diffs" | "separated_diffs" => kit::redecorate(),
                "sort_newest" | "show_where_message_is_from" | "messages_to_display_at_once" if self.window_open => self.draw_log(),
                "message_limit" | "time_cleanup_minutes" | "cache_limit" => {
                    self.last_cleanup = 0;
                    self.trim_and_save(kit::now_ms());
                }
                _ => {}
            }
        }
        if redraw {
            self.draw_page();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if !self.ensure_log() {
            return Ok(());
        }
        match &event {
            Event::MessageCreate(_) => {
                if let Some(message) = event.message().filter(|message| message.room.starts_with("discord:")) {
                    self.handle_create(&message);
                }
            }
            Event::MessageUpdate(_) => {
                if let Some(message) = event.message().filter(|message| message.room.starts_with("discord:")) {
                    self.handle_update(&event, &message);
                }
            }
            Event::MessageDelete(_) => {
                if event.room().is_some_and(|room| room.starts_with("discord:")) {
                    self.handle_delete(&event);
                }
            }
            Event::RoomSelected(_) => {
                let room = event.room().map(str::to_owned).or_else(|| event.payload()["id"].as_str().map(str::to_owned));
                if let Some(room) = room {
                    self.opened.retain(|known| known != &room);
                    self.opened.push_back(room.clone());
                    while self.opened.len() > OPENED {
                        self.opened.pop_front();
                    }
                    self.current = Some(room.clone());
                    // What Yapfast has loaded of it counts as remembered, so an edit
                    // to an older message is seen as an edit.
                    if room.starts_with("discord:")
                        && let Some(HostReturn::Ok(Value::Array(messages))) = self.host.ask(method::MESSAGES_HISTORY, json!({ "room": room, "limit": 100 }), "history")
                    {
                        for message in messages.into_iter().filter_map(|message| yapfast_pdk::json::from_value::<yapfast_pdk::event::MessageView>(message).ok()) {
                            let id = message.id.clone();
                            if !self.seen.contains_key(&id) {
                                self.handle_create(&message);
                            }
                        }
                    }
                    self.banner();
                }
            }
            _ => match event.kind().to_string().as_str() {
                "server_join" => {
                    if let (Some(server), Some(name)) = (event.payload()["server"].as_str(), event.payload()["name"].as_str()) {
                        self.server_names.insert(server.to_owned(), name.to_owned());
                    }
                }
                "account_ready" if self.on("clear_logs_on_restart") => {
                    self.clear_all();
                    kit::redecorate();
                }
                _ => {}
            },
        }
        Ok(())
    }

    fn command(&mut self, _ctx: &Context<'_>, command: Command) -> Result<Reply> {
        self.ensure_log();
        self.open_log(command.string("search").unwrap_or_default());
        Ok(Reply::None)
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        if !self.ensure_log() {
            return ui::toast("Couldn't read the log just now. Try again in a moment.");
        }
        match input {
            Input::Dismissed { slot } if slot == "dialog" => {
                self.window_open = false;
                self.clearing = None;
            }
            Input::Menu { action, target } => self.menu(&action, &target),
            Input::Widget { slot, id, value, .. } => match slot.as_str() {
                "settings.page" => self.page_input(&id, &value),
                "dialog" => self.window_input(&id, &value),
                "banner" => {
                    match id.as_str() {
                        "banner.toggle" => {
                            if let Some(room) = self.current.clone()
                                && !self.expanded.remove(&room)
                            {
                                self.expanded.insert(room);
                            }
                            kit::redecorate();
                            self.banner();
                        }
                        "banner.logs" => {
                            let filter = self.current.as_ref().map(|room| format!("channel:{room}")).unwrap_or_default();
                            self.open_log(&filter);
                        }
                        _ => {}
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
}

yapfast_plugin!(Logger);
kit::export!(decorate: Logger);

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(id: &str, at: u64, body: &str) -> Rec {
        Rec { id: id.into(), room: "discord:1:2".into(), author: "9".into(), name: "ada".into(), body: body.into(), at, ..Rec::default() }
    }

    #[test]
    fn every_manifest_setting_is_on_a_section() {
        assert!(form::missing(MANIFEST, SECTIONS).is_empty(), "{:?}", form::missing(MANIFEST, SECTIONS));
    }

    #[test]
    fn a_big_log_exports_in_files_a_save_can_hold() {
        let big = "x".repeat(2000);
        let log: Vec<Rec> = (0..1200).map(|n| rec(&format!("d:{n}"), n, &big)).collect();
        let parts = export_parts(&log);
        assert!(parts.len() > 2, "{}", parts.len());
        assert_eq!(parts.iter().map(|(_, count)| count).sum::<usize>(), 1200);
        for (text, _) in &parts {
            assert!(text.len() <= SAVE_BYTES + 3000, "{}", text.len());
            let parsed: Value = yapfast_pdk::json::from_str(text).expect("each part is a whole file");
            assert!(parsed["messages"].is_array());
        }
        let one = export_parts(&[rec("d:1", 1, "hi")]);
        assert_eq!(one.len(), 1);
        assert!(one[0].0.starts_with("{\n  \"messages\": [\n    {"), "{}", one[0].0);
    }
}
