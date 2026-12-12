//! Message Logger: deleted messages stay, edits are remembered.
//!
//! Re-implemented from the behaviour of Vencord's MessageLogger, Equicord's
//! MessageLoggerEnhanced (GPL-3.0) and BetterDiscord's MessageLoggerV2; no code
//! of them is used. Yapfast keeps a deleted row on screen for a plugin with
//! `messages.retain`, drawn as `messages.retain_style` says; this plugin keeps
//! what messages said, logs deletions and edits for the conversations its
//! scope allows, keeps deleted pictures up to a size the person sets, and has
//! its own settings page: sections, and pickers for the servers, channels,
//! conversations and people it logs or leaves out.

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};

use kit::{Decorate, DecorateRequest, Decoration, Host, ui};
use serde::{Deserialize, Serialize};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

pub mod config;
use config::{Config, Named};

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// Messages kept in memory for what they said, the newest kept.
const SEEN: usize = 3000;
/// Edited messages whose earlier versions are kept.
const EDITED: usize = 1000;
/// The lists, with the words the page uses for each.
const LISTS: [(&str, &str); 4] = [("servers", "Guilds"), ("channels", "Channels"), ("dms", "DMs"), ("people", "Users")];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Said {
    pub room: String,
    pub author: String,
    pub name: String,
    pub body: String,
    pub at: u64,
    #[serde(default)]
    pub bot: bool,
    /// A webhook sent it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub webhook: bool,
    /// Its files' names.
    #[serde(default)]
    pub files: Vec<String>,
    /// Its files' `media` addresses, which `media.get` reads.
    #[serde(default, skip_serializing)]
    pub media: Vec<String>,
    #[serde(default, skip_serializing)]
    pub mentions_me: bool,
    /// Sent by this account (a delete event of a message Yapfast didn't hold carries no `own`).
    #[serde(default, skip_serializing)]
    pub own: bool,
    /// The author's avatar, for the log's rows.
    #[serde(default, skip_serializing)]
    pub avatar: String,
}

impl Said {
    fn of(message: &yapfast_pdk::event::MessageView) -> Said {
        Said {
            room: message.room.clone(),
            author: message.author.id.clone(),
            name: message.author.display_name.clone().unwrap_or(message.author.name.clone()),
            body: message.body.clone(),
            at: message.at,
            bot: message.author.bot,
            webhook: message.webhook,
            files: message.attachments.iter().map(|file| file.name.clone()).collect(),
            media: message.attachments.iter().map(|file| file.media.clone()).collect(),
            mentions_me: message.mentions_me,
            own: message.author.own,
            avatar: message.author.avatar.clone().unwrap_or_default(),
        }
    }
}

/// A message Yapfast kept on screen as deleted, whether or not it was logged,
/// and whether the person cleared it since: a cleared one is hidden, as
/// Vencord's Clear Message History takes it out of the channel's view.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Gone {
    pub id: String,
    pub room: String,
    #[serde(default)]
    pub cleared: bool,
}

/// The most deleted messages remembered for clearing.
const GONE: usize = 2000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// `deleted` or `edited`.
    pub kind: String,
    pub message: String,
    pub said: Said,
    /// For an edit, what it says now.
    #[serde(default)]
    pub now: String,
    pub when: u64,
    /// Storage keys of the files kept from it, beside `said.files`.
    #[serde(default)]
    pub kept: Vec<Option<String>>,
    /// A deleted message that mentioned you: a ghost ping.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ghost: bool,
}

/// Discord's raw text (`<@id>`, `<:name:id>`, `<t:..>`, which is what a live message holds) as
/// the words a person reads; a mention reads as the name seen for that id, else `@user`.
pub fn readable(text: &str, names: &HashMap<String, String>) -> String {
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
        } else if let Some(id) = inside.strip_prefix('@').map(|id| id.strip_prefix('!').unwrap_or(id)).filter(|id| digits(id)) {
            Some(names.get(id).map_or_else(|| "@user".to_owned(), |name| format!("@{name}")))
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

fn plain_words(text: &str) -> String {
    readable(text, &HashMap::new())
}

/// A server's best name: the one Yapfast gave in a `server_join`, or else
/// its first channels', as "#general, #memes +3".
pub fn server_label(rooms: &[Value], server: &str) -> String {
    let names: Vec<&str> = rooms.iter().filter(|room| room["server"] == server).filter_map(|room| room["name"].as_str()).collect();
    match names.len() {
        0 => format!("Server {server}"),
        1 | 2 => format!("Server · {}", names.iter().map(|name| format!("#{name}")).collect::<Vec<_>>().join(", ")),
        more => format!("Server · #{}, #{} +{}", names[0], names[1], more - 2),
    }
}

/// One line of the text export.
pub fn line(entry: &Entry) -> String {
    let files = if entry.said.files.is_empty() { String::new() } else { format!(" with files {:?}", entry.said.files) };
    match entry.kind.as_str() {
        "edited" => format!("[{}] {} in {} edited: {:?} -> {:?}", entry.when, entry.said.name, entry.said.room, entry.said.body, entry.now),
        _ => format!("[{}] {} in {} deleted: {:?}{files}", entry.when, entry.said.name, entry.said.room, entry.said.body),
    }
}

/// Drops entries past `keep` and older than `minutes`, except the ones in
/// `spare` (Preserve Current Channel's open conversation) from the latter.
pub fn trim(log: &mut Vec<Entry>, keep: usize, minutes: u32, now: u64, spare: Option<&str>) {
    if minutes > 0 && now > 0 {
        let oldest = now.saturating_sub(minutes as u64 * 60_000);
        log.retain(|entry| entry.when >= oldest || spare == Some(entry.said.room.as_str()));
    }
    let over = log.len().saturating_sub(keep.max(1));
    log.drain(..over);
}

/// `YYYY-MM-DD HH:MM` in UTC for Unix milliseconds.
pub fn when_text(ms: u64) -> String {
    let secs = ms / 1000;
    let (days, rest) = (secs / 86_400, secs % 86_400);
    // Howard Hinnant's civil-from-days.
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02} {:02}:{:02}", rest / 3600, rest % 3600 / 60)
}

/// The log window's three tabs, as MessageLoggerEnhanced names them.
pub const TABS: [&str; 3] = ["Deleted", "Edited", "Ghost Pinged"];

/// Whether `entry` belongs on `tab`.
fn on_tab(entry: &Entry, tab: &str) -> bool {
    match tab {
        "Deleted" => entry.kind == "deleted",
        "Edited" => entry.kind == "edited",
        _ => entry.kind == "deleted" && entry.ghost,
    }
}

/// Whether `entry` says `filter` or is by that name.
fn matches(entry: &Entry, filter: &str) -> bool {
    let filter = filter.trim().to_lowercase();
    filter.is_empty()
        || entry.said.body.to_lowercase().contains(&filter)
        || entry.said.name.to_lowercase().contains(&filter)
        || entry.now.to_lowercase().contains(&filter)
}

/// Rows and cells a tree's part counts for, as Yapfast caps them.
fn nodes(value: &Value) -> usize {
    match value {
        Value::Object(map) => {
            let own = usize::from(map.contains_key("kind") || map.contains_key("cells"));
            own + map.values().map(nodes).sum::<usize>()
        }
        Value::Array(items) => items.iter().map(nodes).sum(),
        _ => 0,
    }
}

/// What the log window shows besides the log: the filter, the order, how
/// many of each tab, and where each message was.
pub struct LogView<'a> {
    pub filter: &'a str,
    pub newest: bool,
    pub shown: usize,
    pub avatars: &'a HashMap<String, String>,
    pub place: &'a dyn Fn(&str) -> String,
}

/// The log window, as MessageLoggerEnhanced's: the Deleted, Edited and
/// Ghost Pinged tabs and Filter Messages over the messages, and Sort,
/// Clear visible logs and Clear all logs under them.
pub fn log_tree(log: &[Entry], view: &LogView<'_>) -> Value {
    // Enhanced's order: the tabs, then Filter Messages, then the messages.
    // The filter is the first row of each tab's pane (one is drawn at a
    // time), all with the same id and words.
    let mut rows = Vec::new();
    // Every tab's messages are in the tree (the window keeps which tab is
    // open), so they share the tree's 256 rows and cells.
    let mut budget = 232usize;
    let mut panes = Vec::new();
    for tab in TABS {
        let mut order: Vec<(usize, &Entry)> = log.iter().enumerate().filter(|(_, entry)| on_tab(entry, tab) && matches(entry, view.filter)).collect();
        if view.newest {
            order.reverse();
        }
        // Sort sits beside the filter, above the list, so it never reads as part of the last entry.
        let sort = ui::small(ui::secondary("sort", if view.newest { "Sort Oldest First" } else { "Sort Newest First" }));
        let mut pane = vec![ui::row([ui::fill(ui::input("filter", "Filter Messages", view.filter)), sort])];
        budget = budget.saturating_sub(2);
        if log.is_empty() {
            pane.push(ui::row([ui::empty_state("", "Empty eh", "")]));
        } else if order.is_empty() {
            let others: Vec<&str> = TABS.iter().copied().filter(|other| *other != tab).collect();
            pane.push(ui::row([ui::empty_state("", &format!("No results in {tab}."), &format!("Maybe try {} or {}", others[0], others[1]))]));
        }
        let mut drawn = 0;
        for (index, entry) in order.iter().take(view.shown) {
            let mut part = Vec::new();
            let avatar = view.avatars.get(&entry.said.author).map(String::as_str).unwrap_or_default();
            let place = (view.place)(&entry.said.room);
            // Enhanced's row: avatar, name and time, the words, then where
            // it was from (Show Where Message Is From), red when deleted.
            part.push(ui::row([ui::list_row(avatar, &entry.said.name, &when_text(entry.when), true, [])]));
            part.push(ui::row([ui::text(&plain_words(&entry.said.body))]));
            if !place.is_empty() {
                let (verb, tone) = match (entry.kind.as_str(), entry.ghost) {
                    (_, true) => ("Ghost pinged in", Some("danger")),
                    ("edited", _) => ("Edited in", None),
                    _ => ("Deleted in", Some("danger")),
                };
                // A muted cell takes no colour of its own; a text cell does.
                let words = format!("{verb} {place}");
                part.push(ui::row([match tone { Some(tone) => ui::toned(ui::text(&words), tone), None => ui::muted(&words) }]));
            }
            if entry.kind == "edited" {
                part.push(ui::row([ui::muted(&format!("Now: {}", plain_words(&entry.now)))]));
            }
            for (number, (name, key)) in entry.said.files.iter().zip(entry.kept.iter().chain(std::iter::repeat(&None))).enumerate() {
                part.push(ui::row([match key {
                    Some(_) => ui::list_row("", name, "", false, [ui::ghost(&format!("save.{index}.{number}"), "Save")]),
                    None => ui::list_row("", name, "Not kept", false, []),
                }]));
            }
            let cost: usize = part.iter().map(nodes).sum();
            if cost > budget {
                break;
            }
            budget -= cost;
            pane.extend(part);
            drawn += 1;
        }
        if drawn < order.len() && budget >= 2 {
            budget -= 2;
            pane.push(ui::row([ui::small(ui::secondary("more", "Load more"))]));
        }
        panes.push(json!({ "label": tab, "rows": pane }));
    }
    rows.push(ui::row([json!({ "kind": "tabs", "id": "tab", "tabs": panes })]));
    let visible = log.iter().filter(|entry| matches(entry, view.filter)).count();
    // Enhanced's footer: Sort, then the two Clear buttons. The plugin
    // window is narrower than Enhanced's large modal and squeezes three
    // buttons' words onto two lines, so Sort sits beside the filter and the
    // two Clear buttons at the end under the list.
    rows.push(ui::end_buttons([
        ui::enabled(ui::danger("clear.visible", "Clear visible logs"), visible > 0),
        ui::danger("clear.all", "Clear all logs"),
    ]));
    ui::tree(rows)
}

#[derive(Default)]
struct Logger {
    host: Host,
    config: Option<Config>,
    /// The deleted rows Yapfast keeps, as stored under `gone`.
    gone: Option<Vec<Gone>>,
    seen: HashMap<String, Said>,
    order: VecDeque<String>,
    /// People seen, for the people picker.
    names: HashMap<String, String>,
    /// People's avatars, from their messages.
    avatars: HashMap<String, String>,
    /// Servers' names, from `server_join` and `servers.list`.
    server_names: HashMap<String, String>,
    /// Servers' icons, from `servers.list`.
    server_icons: HashMap<String, String>,
    /// Whether `servers.list` was asked.
    servers_asked: bool,
    /// Whether each room is age-restricted, as asked.
    nsfw: HashMap<String, bool>,
    /// Deleted rows the person opened up, when deleted rows are collapsed.
    opened: BTreeSet<String>,
    /// The picker's current choice in each list, by its label.
    choosing: HashMap<String, String>,
    /// Each list's candidates, label to entry, as last drawn.
    candidates: HashMap<String, Vec<(String, Named)>>,
    /// The log window's Filter Messages.
    filter: String,
    /// How many of each tab's messages the log window shows.
    shown: usize,
    /// Which Clear the open "Clear logs" alert asks about.
    confirming: Option<String>,
    /// Muted servers, and muted channels by their own id, as `servers.list`
    /// last said (Ignore Muted Guilds / Channels).
    muted_servers: HashSet<String>,
    muted_channels: HashSet<String>,
    /// People you blocked, as `people.blocked` said (Ignore Blocked Users).
    blocked: HashSet<String>,
    /// An Import logs file being read: its body and the bytes so far.
    reading: Option<(u64, Vec<u8>)>,
}

impl Logger {
    fn config(&mut self) -> &Config {
        if self.config.is_none() {
            let mut config = self.host.get::<Config>("config").unwrap_or_default();
            if config.migrate() {
                self.host.put("config", &config);
            }
            self.config = Some(config);
        }
        self.config.as_ref().expect("just set")
    }

    fn change(&mut self, edit: impl FnOnce(&mut Config)) {
        let mut config = self.config().clone();
        edit(&mut config);
        self.host.put("config", &config);
        self.config = Some(config);
    }

    fn ignored(&mut self, said: &Said, own: bool) -> bool {
        let config = self.config().clone();
        let (server, channel) = kit::text::room_parts(&said.room).unwrap_or(("", said.room.as_str()));
        let wanted = config.scope.wanted(&said.room, &said.author)
            // Enhanced's Always Log Current Channel: the open conversation is
            // logged though the allowlist doesn't name it.
            || (config.scope.allow && config.current && self.selected().as_deref() == Some(said.room.as_str()));
        (own && config.own)
            || (said.bot && config.bots)
            || (said.webhook && config.webhooks)
            || (config.blocked && self.blocked.contains(&said.author))
            || (config.muted_servers && self.muted_servers.contains(server))
            || (config.muted_channels && self.muted_channels.contains(channel))
            || !wanted
            || (config.nsfw && self.is_nsfw(&said.room))
    }

    /// Asks who you blocked, for Ignore Blocked Users.
    fn ask_blocked(&mut self) {
        if self.config().blocked
            && let Some(answer) = self.host.ask(method::PEOPLE_BLOCKED, json!({}), "blocked")
        {
            self.blocked_answered(&answer);
        }
    }

    /// The conversation on screen, when Yapfast says it at once.
    fn selected(&mut self) -> Option<String> {
        match self.host.ask(method::ROOMS_SELECTED, json!({}), "selected")? {
            HostReturn::Ok(room) => room["id"].as_str().map(str::to_owned),
            _ => None,
        }
    }

    fn is_nsfw(&mut self, room: &str) -> bool {
        if let Some(known) = self.nsfw.get(room) {
            return *known;
        }
        let nsfw = matches!(self.host.ask(method::ROOMS_GET, json!({ "room": room }), "room"), Some(HostReturn::Ok(found)) if found["nsfw"] == true);
        self.nsfw.insert(room.to_owned(), nsfw);
        nsfw
    }

    fn remember(&mut self, id: String, said: Said) {
        if !said.author.is_empty() && !said.name.is_empty() {
            self.names.insert(said.author.clone(), said.name.clone());
        }
        if !said.author.is_empty() && said.avatar.starts_with("https://") {
            self.avatars.insert(said.author.clone(), said.avatar.clone());
        }
        if self.seen.insert(id.clone(), said).is_none() {
            self.order.push_back(id);
            while self.order.len() > SEEN {
                if let Some(old) = self.order.pop_front() {
                    self.seen.remove(&old);
                }
            }
        }
    }

    fn log(&mut self, entry: Entry) {
        let config = self.config().clone();
        if !config.save {
            return;
        }
        let mut log: Vec<Entry> = self.host.get("log").unwrap_or_default();
        log.push(entry);
        self.trim_and_put(log);
    }

    /// The log cut to the Message Limit and the Time Based Cleanup, stored.
    fn trim_and_put(&mut self, mut log: Vec<Entry>) {
        let config = self.config().clone();
        let spare = if config.preserve_current && config.minutes > 0 { self.selected() } else { None };
        trim(&mut log, config.most(), config.minutes, kit::now_ms(), spare.as_deref());
        self.host.put("log", &log);
    }

    /// Keeps a deleted message's files, each up to the size set, the oldest
    /// going first past the total.
    fn keep_files(&mut self, message: &str, said: &Said) -> Vec<Option<String>> {
        let config = self.config().clone();
        if !config.attachments || !config.save {
            return vec![None; said.files.len()];
        }
        let mut index: Vec<(String, u64)> = self.host.get("files").unwrap_or_default();
        let mut kept = Vec::new();
        for (number, (name, media)) in said.files.iter().zip(&said.media).enumerate() {
            if !config.keeps_file(name) {
                kept.push(None);
                continue;
            }
            let answer = self.host.ask(method::MEDIA_GET, json!({ "url": media }), "media");
            let Some(HostReturn::Ok(file)) = answer else {
                kept.push(None);
                continue;
            };
            let bytes = file["bytes"].as_u64().unwrap_or(u64::MAX);
            if bytes > config.file_kb as u64 * 1024 || file["bytes_base64"].as_str().is_none() {
                kept.push(None);
                continue;
            }
            let key = format!("file:{message}:{number}");
            self.host.put(&key, &json!({ "name": name, "bytes_base64": file["bytes_base64"] }));
            index.push((key.clone(), bytes));
            kept.push(Some(key));
        }
        let total = config.files_total_kb as u64 * 1024;
        while index.iter().map(|(_, bytes)| bytes).sum::<u64>() > total && !index.is_empty() {
            let (old, _) = index.remove(0);
            self.host.remove(&old);
        }
        self.host.put("files", &index);
        kept
    }

    fn versions(&self, message: &str) -> Vec<String> {
        let edits: std::collections::BTreeMap<String, Vec<String>> = self.host.get("edits").unwrap_or_default();
        edits.get(message).cloned().unwrap_or_default()
    }

    /// Tells Yapfast how kept deleted messages look; a build without the
    /// call answers `unsupported`, and the look applies once it has it.
    fn apply_look(&mut self) {
        let look = self.config().look.clone();
        kit::post(
            "messages.retain_style",
            json!({ "red_text": look.red_text, "red_ground": look.red_ground, "strike": look.strike, "faded": look.faded, "tag": look.tag }),
        );
    }

    /// Where a logged message was, as MessageLoggerEnhanced's "Show Where
    /// Message Is From": its channel and server, or that it was a DM.
    fn place_of(&self, room: &str) -> String {
        let Some((server, _)) = kit::text::room_parts(room) else { return String::new() };
        if server == "@me" {
            return "DM".to_owned();
        }
        let channel = self.candidates.get("channels").and_then(|all| all.iter().find(|(_, entry)| entry.id == room)).map(|(label, _)| label.clone());
        let server_name = self.server_names.get(server).cloned();
        match (channel, server_name) {
            (Some(channel), Some(server)) => format!("{channel} ({server})"),
            (Some(channel), None) => channel,
            (None, Some(server)) => server,
            (None, None) => String::new(),
        }
    }

    fn open_log(&mut self, search: &str) {
        self.filter = search.to_owned();
        self.shown = self.page_size();
        self.draw_log();
    }

    /// Enhanced's Messages To Display At Once In Logs: what a tab shows
    /// first and Load more adds (the window's tree cap cuts it shorter).
    fn page_size(&mut self) -> usize {
        (self.config().page_size as usize).clamp(1, 1000)
    }

    fn draw_log(&self) {
        let log: Vec<Entry> = self.host.get("log").unwrap_or_default();
        let newest = self.config.as_ref().is_none_or(|config| config.newest_first);
        let where_from = self.config.as_ref().is_some_and(|config| config.where_from);
        let place = |room: &str| if where_from { self.place_of(room) } else { String::new() };
        let view = LogView { filter: &self.filter, newest, shown: self.shown, avatars: &self.avatars, place: &place };
        ui::dialog(log_tree(&log, &view));
    }

    /// MessageLoggerEnhanced's "Clear logs" alert, before anything is cleared.
    fn confirm_clear(&mut self, what: &str) {
        let log: Vec<Entry> = self.host.get("log").unwrap_or_default();
        let body = match what {
            "visible" => format!("Are you sure you want to clear {} logs", log.iter().filter(|entry| matches(entry, &self.filter)).count()),
            "all" => "Are you sure you want to clear all the logs".to_owned(),
            _ => "Are you sure you want to clear all logs?".to_owned(),
        };
        self.confirming = Some(what.to_owned());
        ui::dialog(ui::tree([
            ui::row([ui::title("Clear logs")]),
            ui::row([ui::text(&plain_words(&body))]),
            ui::dialog_buttons(Some(("clear.cancel", "Cancel")), ("clear.confirm", "Clear"), "danger"),
        ]));
    }

    /// The alert's Clear: the logs it named go, and the window it came from
    /// shows again.
    fn clear_confirmed(&mut self) {
        let Some(what) = self.confirming.take() else { return };
        match what.as_str() {
            "visible" => {
                let filter = self.filter.clone();
                self.forget(&|entry| matches(entry, &filter), &|_| false);
                self.draw_log();
            }
            "all" => {
                self.clear_all();
                self.draw_log();
            }
            _ => {
                self.clear_all();
                ui::clear_slot("dialog");
                ui::toast("Cleared Logs");
            }
        }
    }

    fn gone(&mut self) -> &mut Vec<Gone> {
        if self.gone.is_none() {
            self.gone = Some(self.host.get("gone").unwrap_or_default());
        }
        self.gone.as_mut().expect("just set")
    }

    fn note_gone(&mut self, id: &str, room: &str) {
        let gone = self.gone();
        if gone.iter().any(|g| g.id == id) {
            return;
        }
        gone.push(Gone { id: id.to_owned(), room: room.to_owned(), cleared: false });
        let over = gone.len().saturating_sub(GONE);
        gone.drain(..over);
        let all = gone.clone();
        self.host.put("gone", &all);
    }

    /// Vencord's clearMessageHistory over what `drop` picks from the log and
    /// `hide` from the deleted rows Yapfast keeps: an edited message loses its
    /// earlier versions and kept files, a deleted one is taken out of the
    /// channel's view (it is hidden, for Yapfast keeps the row and a plugin
    /// can't drop it). Returns how many messages that touched.
    fn forget(&mut self, drop: &dyn Fn(&Entry) -> bool, hide: &dyn Fn(&Gone) -> bool) -> usize {
        let log: Vec<Entry> = self.host.get("log").unwrap_or_default();
        let (removed, kept): (Vec<Entry>, Vec<Entry>) = log.into_iter().partition(|entry| drop(entry));
        let mut touched: BTreeSet<String> = removed.iter().map(|entry| entry.message.clone()).collect();
        if !removed.is_empty() {
            self.host.put("log", &kept);
            let mut edits: std::collections::BTreeMap<String, Vec<String>> = self.host.get("edits").unwrap_or_default();
            let mut files: Vec<(String, u64)> = self.host.get("files").unwrap_or_default();
            for entry in &removed {
                edits.remove(&entry.message);
                for key in entry.kept.iter().flatten() {
                    self.host.remove(key);
                    files.retain(|(name, _)| name != key);
                }
            }
            self.host.put("edits", &edits);
            self.host.put("files", &files);
        }
        let mut changed = false;
        for entry in removed.iter().filter(|entry| entry.kind == "deleted") {
            if !self.gone().iter().any(|g| g.id == entry.message) {
                let room = entry.said.room.clone();
                self.gone().push(Gone { id: entry.message.clone(), room, cleared: false });
            }
            let id = entry.message.clone();
            if let Some(g) = self.gone().iter_mut().find(|g| g.id == id && !g.cleared) {
                g.cleared = true;
                changed = true;
            }
        }
        for g in self.gone().iter_mut().filter(|g| !g.cleared) {
            if hide(g) {
                g.cleared = true;
                touched.insert(g.id.clone());
                changed = true;
            }
        }
        if changed {
            let all = self.gone().clone();
            self.host.put("gone", &all);
            kit::redecorate();
        }
        touched.len()
    }

    /// Message Logger's "Clear message history" on one message.
    fn clear_message(&mut self, message: &str) {
        let had_edits = !self.versions(message).is_empty();
        let touched = self.forget(&|entry| entry.message == message, &|g| g.id == message);
        if touched == 0 && had_edits {
            let mut edits: std::collections::BTreeMap<String, Vec<String>> = self.host.get("edits").unwrap_or_default();
            edits.remove(message);
            self.host.put("edits", &edits);
        }
        kit::redecorate();
        ui::toast(if touched > 0 || had_edits { "Cleared this message's history" } else { "Nothing was logged for this message" });
    }

    /// Message Logger's "Clear message log" on a conversation's menu.
    fn clear_room(&mut self, room: &str) {
        let touched = self.forget(&|entry| entry.said.room == room, &|g| g.room == room);
        ui::toast(&format!("Cleared the message log: {touched} message{}", if touched == 1 { "" } else { "s" }));
    }

    fn clear_all(&mut self) {
        self.forget(&|_| true, &|_| true);
        self.host.remove("log");
        self.host.remove("edits");
    }

    fn export(&self) {
        let log: Vec<Entry> = self.host.get("log").unwrap_or_default();
        let json_wanted = self.config.as_ref().is_some_and(|config| config.export == "json");
        let (name, text) = if json_wanted {
            ("message-log.json", yapfast_pdk::json::to_string_pretty(&log).unwrap_or_default())
        } else {
            ("message-log.txt", log.iter().map(line).collect::<Vec<_>>().join("\n"))
        };
        kit::post("files.save", json!({ "name": name, "text": text }));
    }

    /// Adds `entry` to a list, or takes it away.
    fn scope_edit(&mut self, list: &str, entry: Named, add: bool) {
        self.change(|config| {
            if let Some(items) = config.scope.list_mut(list) {
                items.retain(|item| item.id != entry.id);
                if add {
                    items.push(entry);
                }
            }
        });
    }

    /// A context menu's "Log or stop logging this": the target goes on its
    /// list, or comes off it, and the toast says which way it went. (The
    /// older "Don't log this" / "Log this" actions still work.)
    fn menu_scope(&mut self, action: &str, target: &str) {
        let toggled = match action {
            "toggle-server" => Some(("servers", "server")),
            "toggle-channel" => Some(("channels", "channel")),
            "toggle-dm" => Some(("dms", "dm")),
            "toggle-person" => Some(("people", "person")),
            _ => None,
        };
        // The server menu's target is `discord:<guild>`; rooms and the lists hold the bare guild.
        let target = if action.ends_with("server") { kit::text::server_id(target) } else { target };
        if let Some((list, kind)) = toggled {
            let scope = &self.config().scope;
            let listed = scope.list(list).iter().any(|entry| entry.id == target);
            // Listing is "leave out" in the blocklist mode and "log" in the
            // allowlist mode, so flipping it flips whether this is logged.
            let logged_now = listed == scope.allow;
            let action = format!("{}-{kind}", if logged_now { "skip" } else { "log" });
            return self.menu_scope(&action, target);
        }
        let (log_it, list) = match action {
            "skip-server" => (false, "servers"),
            "log-server" => (true, "servers"),
            "skip-channel" => (false, "channels"),
            "log-channel" => (true, "channels"),
            "skip-dm" => (false, "dms"),
            "log-dm" => (true, "dms"),
            "skip-person" => (false, "people"),
            "log-person" => (true, "people"),
            _ => return,
        };
        let allow = self.config().scope.allow;
        // Listing is "leave out" in the blocklist mode and "log" in the allowlist mode.
        let add = log_it == allow;
        let name = self.name_of(list, target);
        let icon = match list { "people" => self.avatars.get(target).cloned().unwrap_or_default(), "servers" => self.server_icons.get(target).cloned().unwrap_or_default(), _ => String::new() };
        self.scope_edit(list, Named { id: target.to_owned(), name: name.clone(), icon }, add);
        ui::toast(&if log_it { format!("Logging {name} from now on") } else { format!("Left {name} out of the log") });
        self.draw_page();
    }

    fn name_of(&mut self, list: &str, id: &str) -> String {
        match list {
            "people" => {
                if let Some(name) = self.names.get(id) {
                    return name.clone();
                }
                match self.host.ask(method::PEOPLE_GET, json!({ "person": id }), "person") {
                    Some(HostReturn::Ok(person)) if !person.is_null() => person["display_name"].as_str().or(person["name"].as_str()).unwrap_or(id).to_owned(),
                    _ => format!("User {id}"),
                }
            }
            "servers" => {
                let rooms = self.rooms();
                self.server_names.get(id).cloned().unwrap_or_else(|| server_label(&rooms, id))
            }
            _ => match self.host.ask(method::ROOMS_GET, json!({ "room": id }), "room") {
                Some(HostReturn::Ok(room)) if !room.is_null() => {
                    let name = room["name"].as_str().unwrap_or(id);
                    if list == "channels" { format!("#{name}") } else { name.to_owned() }
                }
                _ => id.to_owned(),
            },
        }
    }

    fn rooms(&mut self) -> Vec<Value> {
        match self.host.ask(method::ROOMS_LIST, json!({ "limit": 400 }), "rooms") {
            Some(HostReturn::Ok(Value::Array(rooms))) => rooms,
            _ => Vec::new(),
        }
    }

    /// What each list's picker offers: the servers and channels of the
    /// sidebar, its DMs and groups, and the people this plugin has seen.
    fn refresh_candidates(&mut self) {
        if !self.servers_asked {
            self.servers_asked = true;
            if let Some(answer) = self.host.ask(method::SERVERS_LIST, json!({}), "servers") {
                self.servers_answered(&answer);
            }
        }
        let rooms = self.rooms();
        let mut servers: Vec<(String, Named)> = Vec::new();
        let mut channels = Vec::new();
        let mut dms = Vec::new();
        for room in &rooms {
            let id = room["id"].as_str().unwrap_or_default().to_owned();
            let name = room["name"].as_str().unwrap_or_default().to_owned();
            if room["dm"] == true {
                dms.push((name.clone(), Named { id, name, icon: String::new() }));
            } else if let Some(server) = room["server"].as_str() {
                let icon = self.server_icons.get(server).cloned().unwrap_or_default();
                if !servers.iter().any(|(_, entry)| entry.id == server) {
                    let label = self.server_names.get(server).cloned().unwrap_or_else(|| server_label(&rooms, server));
                    servers.push((label.clone(), Named { id: server.to_owned(), name: label, icon: icon.clone() }));
                }
                let label = format!("#{name}");
                channels.push((label.clone(), Named { id, name: label, icon }));
            }
        }
        let mut people: Vec<(String, Named)> = self
            .names
            .iter()
            .map(|(id, name)| (name.clone(), Named { id: id.clone(), name: name.clone(), icon: self.avatars.get(id).cloned().unwrap_or_default() }))
            .collect();
        people.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
        for list in [&mut servers, &mut channels, &mut dms, &mut people] {
            list.truncate(64);
        }
        self.candidates = HashMap::from([("servers".into(), servers), ("channels".into(), channels), ("dms".into(), dms), ("people".into(), people)]);
    }

    /// `servers.list`'s answer: each server's name and icon.
    fn servers_answered(&mut self, answer: &HostReturn) -> bool {
        let HostReturn::Ok(Value::Array(servers)) = answer else { return false };
        self.muted_servers.clear();
        self.muted_channels.clear();
        for server in servers {
            if let (Some(id), Some(name)) = (server["id"].as_str(), server["name"].as_str()) {
                self.server_names.insert(id.to_owned(), name.to_owned());
                if let Some(icon) = server["icon"].as_str().filter(|icon| icon.starts_with("https://")) {
                    self.server_icons.insert(id.to_owned(), icon.to_owned());
                }
                if server["muted"] == true {
                    self.muted_servers.insert(id.to_owned());
                }
                for channel in server["muted_channels"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                    self.muted_channels.insert(channel.to_owned());
                }
            }
        }
        true
    }

    /// `people.blocked`'s answer: who Ignore Blocked Users leaves out.
    fn blocked_answered(&mut self, answer: &HostReturn) {
        let HostReturn::Ok(Value::Array(people)) = answer else { return };
        self.blocked = people.iter().filter_map(|person| person["id"].as_str()).map(|id| kit::text::discord_id(id).unwrap_or(id).to_owned()).collect();
    }

    /// Enhanced's Import logs: a file this plugin's Export logs wrote as
    /// JSON, its entries added to the log (ones already there are skipped).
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
            let Some(body) = value["body"].as_u64().filter(|_| value["opened"] == true) else { return };
            self.reading = Some((body, Vec::new()));
            return self.read_more();
        }
        let Some((body, mut bytes)) = self.reading.take() else { return };
        let piece = value["data_base64"].as_str().and_then(yapfast_pdk::wire::base64::decode).unwrap_or_default();
        bytes.extend_from_slice(&piece);
        if value["eof"] != true && !piece.is_empty() {
            self.reading = Some((body, bytes));
            return self.read_more();
        }
        kit::post(method::HTTP_RELEASE, json!({ "body": body }));
        let Ok(found) = yapfast_pdk::json::from_slice::<Vec<Entry>>(&bytes) else {
            return ui::toast("Couldn't import the logs: the file isn't a JSON log Export logs wrote");
        };
        let mut log: Vec<Entry> = self.host.get("log").unwrap_or_default();
        let before = log.len();
        for entry in found {
            if !log.iter().any(|known| known.kind == entry.kind && known.message == entry.message && known.when == entry.when) {
                log.push(Entry { kept: Vec::new(), ..entry });
            }
        }
        let added = log.len() - before;
        log.sort_by_key(|entry| entry.when);
        self.trim_and_put(log);
        ui::toast(&format!("Imported {added} logs"));
    }

    fn read_more(&mut self) {
        let Some((body, bytes)) = &self.reading else { return };
        let payload = json!({ "body": body, "offset": bytes.len(), "length": 512 * 1024 });
        if let Some(answer) = self.host.ask(method::HTTP_READ, payload, "import.read") {
            self.import_reply("import.read", &answer);
        }
    }

    /// The picture a listed entry shows: what it was picked with, or what
    /// is known of it now.
    fn icon_of(&self, list: &str, entry: &Named) -> String {
        if !entry.icon.is_empty() {
            return entry.icon.clone();
        }
        match list {
            "servers" => self.server_icons.get(&entry.id).cloned().unwrap_or_default(),
            "people" => self.avatars.get(&entry.id).cloned().unwrap_or_default(),
            "channels" => kit::text::room_parts(&entry.id).and_then(|(server, _)| self.server_icons.get(server).cloned()).unwrap_or_default(),
            _ => String::new(),
        }
    }

    /// The plugin's own settings page, laid out as the originals' settings
    /// in sections: Vencord MessageLogger's rows first, in its order and
    /// words (each a title, its description under it and the control at the
    /// end), with Equicord's Ignore Self Edits; then what is left out (the
    /// lists, picked by name); then MessageLoggerEnhanced's saved-log rows,
    /// the look, the notifications, and the log buttons.
    fn draw_page(&mut self) {
        self.refresh_candidates();
        let config = self.config().clone();
        let number = |id: &str, value: u32, min: u32, max: u32, step: u32| {
            json!({ "kind": "number", "id": id, "text": "", "value": value.to_string(), "min": min, "max": max, "step": step })
        };
        let switch = |id: &str, label: &str, on: bool, description: &str| ui::row([ui::switch(id, label, description, on)]);
        let style = if config.look.red_ground && !config.look.red_text { "Red overlay" } else { "Red text" };
        let edits = ["Inline", "A line under it", "A card", "Only in the menu"];
        let edits_shown = match config.show_edits.as_str() { "inline" => edits[0], "card" => edits[2], "menu" => edits[3], _ => edits[1] };

        let mut rows = vec![
            ui::row([ui::caption("Deleted and edited")]),
            ui::row([ui::setting("Delete Style", "The style of deleted messages", ui::dropdown("delete_style", "", &["Red text", "Red overlay"], style))]),
            switch("deletes", "Log Deletes", config.deletes, "Whether to log deleted messages"),
            switch("collapse", "Collapse Deleted", config.collapse, "Whether to collapse deleted messages, similar to blocked messages"),
            switch("edits", "Log Edits", config.edits, "Whether to log edited messages"),
            switch("attachments", "Log Deleted Attachments", config.attachments, "Whether to log deleted attachments"),
            ui::row([ui::setting("Inline Edits", "Whether to display edit history as part of message content, and how", ui::dropdown("show_edits", "", &edits, edits_shown))]),
            switch("bots", "Ignore Bots", config.bots, "Whether to ignore messages by bots"),
            switch("own", "Ignore Self", config.own, "Whether to ignore messages by yourself"),
            ui::row([ui::enabled(ui::switch("own_edits", "Ignore Self Edits", "Whether to ignore edits by yourself", config.own_edits || config.own), !config.own)]),
        ];

        // Vencord's Ignore Users, Channels and Guilds, and Enhanced's
        // whitelist: picked by name here, not typed as ids.
        rows.push(ui::row([ui::caption("What is logged")]));
        rows.extend([
            switch("webhooks", "Ignore Webhooks", config.webhooks, "Whether to ignore messages by webhooks"),
            switch("blocked", "Ignore Blocked Users", config.blocked, "Whether to ignore messages by people you blocked"),
            switch("muted_servers", "Ignore Muted Guilds", config.muted_servers, "Messages in muted guilds will not be logged. Whitelisted users/channels in muted guilds will still be logged."),
            switch("muted_channels", "Ignore Muted Channels", config.muted_channels, "Messages in muted channels will not be logged. Whitelisted users/channels in muted guilds will still be logged."),
            switch("nsfw", "Ignore NSFW Channels", config.nsfw, "Whether to ignore messages in age-restricted channels"),
        ]);
        let modes = ["Everything except what's listed", "Only what's listed"];
        rows.push(ui::row([ui::setting("Log", "", ui::segmented("mode", &modes, modes[usize::from(config.scope.allow)]))]));
        rows.push(ui::row([ui::muted("Right-click a server, channel, conversation or person for Don't log this or Log this.")]));
        if config.scope.allow {
            rows.push(switch("always_dms", "Always Log Direct Messages", config.scope.always_dms, "Always log DMs"));
            rows.push(switch("current", "Always Log Current Channel", config.current, "Always log current selected channel."));
        }
        // A list with nothing in it and nothing to add yet is left out; one
        // empty state stands for all of them.
        let mut unpicked = false;
        for (list, title) in LISTS {
            let entries = config.scope.list(list);
            let offered = self.candidates.get(list).is_some_and(|all| !all.is_empty());
            if entries.is_empty() && !offered {
                unpicked = true;
                continue;
            }
            let title = if config.scope.allow { format!("Whitelisted {title}") } else { format!("Ignore {title}") };
            let caption = if entries.is_empty() { title } else { format!("{title} \u{b7} {}", entries.len()) };
            rows.push(ui::row([ui::caption(&caption)]));
            for (index, entry) in entries.iter().enumerate() {
                let icon = self.icon_of(list, entry);
                rows.push(ui::row([ui::list_row(&icon, &entry.name, "", list != "servers" && list != "channels", [ui::ghost(&format!("remove.{list}.{index}"), "Remove")])]));
            }
            let options: Vec<(String, String)> = self.candidates.get(list).map(|all| all.iter().map(|(label, entry)| (label.clone(), entry.icon.clone())).collect()).unwrap_or_default();
            if options.is_empty() {
                rows.push(ui::row([ui::muted("Nothing more to add.")]));
            } else {
                let chosen = self.choosing.get(list).cloned().unwrap_or_else(|| options[0].0.clone());
                rows.push(ui::row([ui::setting_with("", "", [
                    ui::picker_with_icons(&format!("pick.{list}"), "", &options, &chosen),
                    ui::small(ui::secondary(&format!("add.{list}"), "Add")),
                ])]));
            }
        }

        if unpicked {
            rows.push(ui::row([ui::empty_state(
                "inbox",
                "Nothing to pick yet",
                "Servers and channels show up here once they load, and people once they write while Message Logger runs. Or right-click one.",
            )]));
        }
        rows.extend(ui::group("Saved logs", [
            switch("save", "Save Messages", config.save, "Whether to save the deleted and edited messages."),
            ui::row([ui::setting("Message Limit", "Maximum number of messages to save. Older messages are deleted when the limit is reached. 0 means there is no limit", number("keep", config.keep, 0, config::MOST_KEPT, 10))]),
            ui::row([ui::setting("Time Based Cleanup Minutes", "Automatically remove logged messages older than this many minutes. Set to 0 to disable time-based cleanup.", number("minutes", config.minutes, 0, 5_256_000, 60))]),
            ui::row([ui::enabled(ui::switch("preserve_current", "Preserve Current Channel", "When enabled, messages in your currently selected channel are not affected by time-based cleanup.", config.preserve_current), config.minutes > 0)]),
            switch("clear_on_start", "Clear Logs On Restart", config.clear_on_start, "Clear logs when Yapfast restarts."),
            ui::row([ui::setting("Attachment Size Limit In Kilobytes", "Maximum size of an attachment in kilobytes to save. Attachments larger than this size will not be saved.", number("file_kb", config.file_kb, 16, 700, 16))]),
            ui::row([ui::setting("Attachment Storage Limit In Kilobytes", "All saved attachments together. The oldest go first past this.", number("files_total_kb", config.files_total_kb, 256, 15360, 256))]),
            ui::row([ui::setting("Attachment File Extensions", "Comma separated list of file extensions to save. Attachments with file extensions not in this list will not be saved. Empty saves every kind.", ui::input("extensions", "png,jpg,gif", &config.extensions))]),
            switch("newest_first", "Sort Newest", config.newest_first, "Sort logs by newest."),
            switch("where_from", "Show Where Message Is From", config.where_from, "Show message channel/author name and server name"),
            ui::row([ui::setting("Messages To Display At Once In Logs", "Number of messages to display at once in logs & number of messages to load when loading more messages in logs.", number("page_size", config.page_size, 1, 1000, 5))]),
            ui::row([ui::setting("Export Format", "The file Export logs writes. Import logs reads a JSON one.", ui::segmented("export_as", &["Text", "JSON"], if config.export == "json" { "JSON" } else { "Text" }))]),
        ]));
        rows.extend(ui::group("Deleted look", [
            switch("strike", "Strikethrough Deleted", config.look.strike, "Draw deleted messages struck through"),
            switch("faded", "Fade Deleted", config.look.faded, "Draw deleted messages faded"),
            switch("tag", "Deleted Tag", config.look.tag, "Mark deleted messages with a deleted tag"),
            ui::row([ui::setting("Edits Shown", "How many earlier versions an edited message shows", number("max_edits", config.max_edits, 1, 50, 1))]),
        ]));
        rows.extend(ui::group("Notifications", [
            switch("ghost_pings", "Ghost Ping Notifications", config.ghost_pings, "Notify you when a message that mentioned you is deleted"),
            switch("toast_deletes", "Toast On Delete", config.toast_deletes, "Show a toast for each deleted message"),
            switch("toast_edits", "Toast On Edit", config.toast_edits, "Show a toast for each edited message"),
        ]));
        rows.push(ui::end_buttons([
            ui::secondary("export", "Export logs"),
            ui::secondary("import", "Import logs"),
            ui::secondary("clear", "Clear logs"),
            ui::primary("open", "Open logs"),
        ]));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn page_input(&mut self, id: &str, value: &str) {
        // A radio button: `<id>.<index>` is the same as the old select's value.
        let radios: [(&str, &[&str]); 2] = [("show_edits", &["Inline", "A line under it", "A card", "Only in the menu"]), ("export_as", &["Text", "JSON"])];
        if let Some((name, index)) = id.rsplit_once('.')
            && let Some((_, options)) = radios.iter().find(|(n, _)| *n == name)
            && let Some(option) = index.parse::<usize>().ok().and_then(|i| options.get(i))
        {
            let option = (*option).to_owned();
            return self.page_input(name, &option);
        }
        let on = value == "true";
        let number = value.trim().parse::<f64>().ok().map(|n| n.round().max(0.0) as u32);
        match id {
            "deletes" => self.change(|c| c.deletes = on),
            "edits" => self.change(|c| c.edits = on),
            "bots" => self.change(|c| c.bots = on),
            "own" => self.change(|c| c.own = on),
            "#opened" => {
                // Muted servers and blocked people as they are now.
                self.servers_asked = false;
                self.ask_blocked();
            }
            "own_edits" => self.change(|c| c.own_edits = on),
            "save" => self.change(|c| c.save = on),
            "webhooks" => self.change(|c| c.webhooks = on),
            "blocked" => {
                self.change(|c| c.blocked = on);
                self.ask_blocked();
            }
            "muted_servers" => self.change(|c| c.muted_servers = on),
            "muted_channels" => self.change(|c| c.muted_channels = on),
            "current" => self.change(|c| c.current = on),
            "preserve_current" => self.change(|c| c.preserve_current = on),
            "clear_on_start" => self.change(|c| c.clear_on_start = on),
            "toast_edits" => self.change(|c| c.toast_edits = on),
            "where_from" => self.change(|c| c.where_from = on),
            "extensions" => {
                // Typed: kept as it is, the page isn't drawn again under the caret.
                let typed = value.chars().take(400).collect::<String>();
                self.change(|c| c.extensions = typed);
                return;
            }
            "nsfw" => self.change(|c| c.nsfw = on),
            "ghost_pings" => self.change(|c| c.ghost_pings = on),
            "toast_deletes" => self.change(|c| c.toast_deletes = on),
            "collapse" => {
                self.change(|c| c.collapse = on);
                kit::redecorate();
            }
            "always_dms" => self.change(|c| c.scope.always_dms = on),
            "attachments" => self.change(|c| c.attachments = on),
            "newest_first" => self.change(|c| c.newest_first = on),
            "red_text" | "red_ground" | "strike" | "faded" | "tag" => {
                self.change(|c| match id {
                    "red_text" => c.look.red_text = on,
                    "red_ground" => c.look.red_ground = on,
                    "strike" => c.look.strike = on,
                    "faded" => c.look.faded = on,
                    _ => c.look.tag = on,
                });
                self.apply_look();
            }
            "mode" => self.change(|c| c.scope.allow = value.starts_with("Only")),
            "delete_style" => {
                let overlay = value == "Red overlay";
                self.change(|c| {
                    c.look.red_text = !overlay;
                    c.look.red_ground = overlay;
                });
                self.apply_look();
            }
            "mode.block" => self.change(|c| c.scope.allow = false),
            "mode.allow" => self.change(|c| c.scope.allow = true),
            "show_edits" => {
                let mode = match value { "Inline" => "inline", "A card" => "card", "Only in the menu" => "menu", _ => "line" };
                self.change(|c| c.show_edits = mode.into());
                kit::redecorate();
            }
            "export_as" => self.change(|c| c.export = if value == "JSON" { "json".into() } else { "text".into() }),
            "max_edits" | "file_kb" | "files_total_kb" | "keep" | "minutes" | "page_size" => {
                let Some(number) = number else { return };
                self.change(|c| match id {
                    "max_edits" => c.max_edits = number.clamp(1, 50),
                    "file_kb" => c.file_kb = number.clamp(16, 700),
                    "files_total_kb" => c.files_total_kb = number.clamp(256, 15360),
                    "keep" => c.keep = number.min(config::MOST_KEPT),
                    "page_size" => c.page_size = number.clamp(1, 1000),
                    _ => c.minutes = number.min(5_256_000),
                });
            }
            "import" => {
                match self.host.ask(method::FILES_OPEN, json!({ "title": "Import logs", "extensions": ["json"] }), "import.opened") {
                    Some(answer) => self.import_reply("import.opened", &answer),
                    None => {}
                }
                return;
            }
            "open" => {
                self.open_log("");
                return;
            }
            "export" => {
                self.export();
                return;
            }
            "clear" => {
                self.confirm_clear("page");
                return;
            }
            _ => {
                if let Some(list) = id.strip_prefix("pick.") {
                    self.choosing.insert(list.to_owned(), value.to_owned());
                    return;
                }
                if let Some(list) = id.strip_prefix("add.") {
                    let Some(candidates) = self.candidates.get(list).cloned() else { return };
                    let label = self.choosing.get(list).cloned().or_else(|| candidates.first().map(|(label, _)| label.clone()));
                    if let Some((_, entry)) = candidates.into_iter().find(|(l, _)| Some(l) == label.as_ref()) {
                        self.scope_edit(list, entry, true);
                    }
                } else if let Some(rest) = id.strip_prefix("remove.") {
                    let Some((list, index)) = rest.split_once('.') else { return };
                    let Ok(index) = index.parse::<usize>() else { return };
                    let list = list.to_owned();
                    self.change(|c| {
                        if let Some(items) = c.scope.list_mut(&list)
                            && index < items.len()
                        {
                            items.remove(index);
                        }
                    });
                } else {
                    return;
                }
            }
        }
        self.draw_page();
    }
}

impl Decorate for Logger {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        // A deleted row that was cleared goes from the channel's view.
        if self.gone().iter().any(|g| g.cleared && g.id == request.message) {
            return Some(json!({ "hide": true }));
        }
        let config = self.config().clone();
        // A deleted row, collapsed until opened, as blocked messages are.
        if config.collapse && !self.opened.contains(&request.message) {
            let log: Vec<Entry> = self.host.get("log").unwrap_or_default();
            if let Some(entry) = log.iter().rev().find(|entry| entry.kind == "deleted" && entry.message == request.message) {
                let tree = ui::tree([ui::row([ui::muted(&format!("A deleted message from {}", entry.said.name)), ui::link("show-deleted", "Show")])]);
                return Some(json!({ "hide": true, "tree": tree }));
            }
        }
        if config.show_edits == "menu" {
            return None;
        }
        let versions = self.versions(&request.message);
        let shown: Vec<&String> = versions.iter().rev().take(config.max_edits.max(1) as usize).collect();
        let last = shown.first()?;
        match config.show_edits.as_str() {
            "card" => {
                let rows = std::iter::once(ui::row([ui::caption("Earlier versions")])).chain(shown.iter().map(|body| ui::row([ui::text(&plain_words(body))])));
                Decoration::card(ui::tree(rows)).into_answer()
            }
            "inline" => {
                // Every earlier version, oldest first, each marked (edited),
                // dimmed above what it says now, as Vencord's inline edits.
                let chain: Vec<String> = shown.iter().rev().map(|body| format!("{} (edited)", plain_words(body))).collect();
                Decoration::annotation(chain.join("\n"), "muted").into_answer()
            }
            _ => Decoration::annotation(format!("Before the edit: {}", plain_words(last)), "muted").into_answer(),
        }
    }
}

impl Plugin for Logger {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        if self.config().clear_on_start {
            self.clear_all();
        }
        self.apply_look();
        self.ask_blocked();
        self.draw_page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let mut redraw = false;
        for (tag, answer) in &answers.replies {
            match tag.as_str() {
                "servers" => redraw |= self.servers_answered(answer),
                "blocked" => self.blocked_answered(answer),
                "import.opened" | "import.read" => self.import_reply(tag, answer),
                _ => {}
            }
        }
        if redraw {
            self.draw_page();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        let own = event.is_own();
        if event.kind().to_string() == "server_join"
            && let (Some(server), Some(name)) = (event.payload()["server"].as_str(), event.payload()["name"].as_str())
        {
            self.server_names.insert(server.to_owned(), name.to_owned());
        }
        match &event {
            Event::MessageCreate(_) => {
                if let Some(message) = event.message() {
                    let said = Said::of(&message);
                    self.remember(message.id, said);
                }
            }
            Event::MessageUpdate(_) => {
                let Some(message) = event.message() else { return Ok(()) };
                let Some(before) = self.seen.get(&message.id).cloned() else {
                    self.remember(message.id.clone(), Said::of(&message));
                    return Ok(());
                };
                // Discord marks a real edit with edited_timestamp, as Vencord's
                // logger checks; an update that only brings an embed, a reaction
                // or a pin is not one, even if the words are drawn differently.
                if !message.edited || before.body == message.body || !self.config().edits || (own && self.config().own_edits) || self.ignored(&before, own) {
                    return Ok(());
                }
                if self.config().toast_edits {
                    ui::toast(&format!("{} edited: {}", before.name, ui::clip(&readable(&message.body, &self.names), 120)));
                }
                let mut edits: std::collections::BTreeMap<String, Vec<String>> = self.host.get("edits").unwrap_or_default();
                edits.entry(message.id.clone()).or_default().push(before.body.clone());
                while edits.len() > EDITED {
                    let first = edits.keys().next().cloned();
                    if let Some(first) = first {
                        edits.remove(&first);
                    }
                }
                self.host.put("edits", &edits);
                self.log(Entry { kind: "edited".into(), message: message.id.clone(), said: before.clone(), now: message.body.clone(), when: event.at(), kept: Vec::new(), ghost: false });
                self.seen.insert(message.id.clone(), Said { body: message.body, ..before });
            }
            Event::MessageDelete(_) => {
                let id = event.payload()["id"].as_str().unwrap_or_default().to_owned();
                let room = event.room().unwrap_or_default().to_owned();
                self.note_gone(&id, &room);
                // Yapfast hands over the message as it was when it had it
                // loaded; otherwise what this plugin saw arrive.
                let given = yapfast_pdk::json::from_value::<yapfast_pdk::event::MessageView>(event.payload()["message"].clone())
                    .ok()
                    .map(|message| Said::of(&message));
                let Some(said) = given.or_else(|| self.seen.get(&id).cloned()) else { return Ok(()) };
                let own = own || said.own;
                let config = self.config().clone();
                if config.ghost_pings && said.mentions_me && !own {
                    kit::post(method::NOTIFY_SEND, json!({ "text": format!("Ghost ping: {} deleted a message that mentioned you: {}", said.name, ui::clip(&readable(&said.body, &self.names), 200)) }));
                }
                if !config.deletes || self.ignored(&said, own) {
                    return Ok(());
                }
                if config.toast_deletes {
                    ui::toast(&format!("{} deleted: {}", said.name, ui::clip(&readable(&said.body, &self.names), 120)));
                }
                let kept = self.keep_files(&id, &said);
                let ghost = said.mentions_me && !own;
                self.log(Entry { kind: "deleted".into(), message: id, said, now: String::new(), when: event.at(), kept, ghost });
            }
            _ => {}
        }
        Ok(())
    }

    fn command(&mut self, _ctx: &Context<'_>, command: Command) -> Result<Reply> {
        if command.name == "logger-clear" {
            self.clear_all();
            return Ok(Reply::notice("Cleared the message log"));
        }
        self.config();
        self.open_log(command.string("search").unwrap_or_default());
        Ok(Reply::None)
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Dismissed { slot } if slot == "dialog" => self.confirming = None,
            Input::Menu { action, target } if action == "history" => {
                // Vencord's Message edit history: a tab for each version,
                // oldest first, the message as it is now last.
                let mut versions = self.versions(&target);
                if let Some(now) = self.seen.get(&target) {
                    versions.push(now.body.clone());
                }
                let last = versions.len();
                // A tabs cell holds at most eight tabs: the newest eight.
                let first = last.saturating_sub(8);
                let panes: Vec<Value> = versions
                    .iter()
                    .enumerate()
                    .skip(first)
                    .map(|(index, body)| {
                        let label = if index + 1 == last && self.seen.contains_key(&target) { "Current".to_owned() } else { format!("Version {}", index + 1) };
                        json!({ "label": label, "rows": [ui::row([ui::text(&plain_words(body))])] })
                    })
                    .collect();
                let mut rows = vec![ui::row([ui::title("Message edit history")])];
                if panes.len() < 2 {
                    rows.push(ui::row([ui::muted("No earlier versions of this message were logged.")]));
                    rows.extend(versions.iter().map(|body| ui::row([ui::text(&plain_words(body))])));
                } else {
                    rows.push(ui::row([json!({ "kind": "tabs", "id": "versions", "tabs": panes })]));
                }
                ui::dialog(ui::tree(rows));
            }
            Input::Menu { action, target } if action == "clear-history" => self.clear_message(&target),
            Input::Menu { action, target } if action == "clear-log" => self.clear_room(&target),
            // Enhanced's header-bar Open logs button.
            Input::Menu { action, .. } if action == "open-logs" => {
                self.config();
                self.open_log("");
            }
            Input::Menu { action, target } => self.menu_scope(&action, &target),
            Input::Widget { slot, id, value, .. } if slot == "settings.page" => self.page_input(&id, &value),
            Input::Widget { slot, id, subject, .. } if slot == "message" && id == "show-deleted" => {
                self.opened.insert(subject);
                kit::redecorate();
            }
            Input::Widget { slot, id, value, .. } if slot == "dialog" => {
                match id.as_str() {
                    "export" => return self.export(),
                    "filter" => {
                        self.filter = value;
                        return self.draw_log();
                    }
                    "more" => {
                        self.shown += self.page_size();
                        return self.draw_log();
                    }
                    "sort" => {
                        self.change(|c| c.newest_first = !c.newest_first);
                        return self.draw_log();
                    }
                    "clear.visible" => return self.confirm_clear("visible"),
                    "clear.all" => return self.confirm_clear("all"),
                    "clear.confirm" => return self.clear_confirmed(),
                    "clear.cancel" => {
                        if self.confirming.take().as_deref() == Some("page") {
                            ui::clear_slot("dialog");
                        } else {
                            self.draw_log();
                        }
                        return;
                    }
                    _ => {}
                }
                if let Some(rest) = id.strip_prefix("save.") {
                    let log: Vec<Entry> = self.host.get("log").unwrap_or_default();
                    let mut parts = rest.split('.');
                    let (Some(index), Some(number)) = (parts.next().and_then(|n| n.parse::<usize>().ok()), parts.next().and_then(|n| n.parse::<usize>().ok())) else { return };
                    let Some(Some(key)) = log.get(index).and_then(|entry| entry.kept.get(number)).cloned() else { return };
                    if let Some(file) = self.host.get::<Value>(&key) {
                        kit::post("files.save", json!({ "name": file["name"], "bytes_base64": file["bytes_base64"] }));
                    }
                }
            }
            _ => {}
        }
    }
}

yapfast_plugin!(Logger);
kit::export!(decorate: Logger);

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(when: u64) -> Entry {
        Entry { kind: "deleted".into(), message: "1".into(), said: Said { name: "ada".into(), room: "r".into(), body: "hi".into(), ..Said::default() }, now: String::new(), when, kept: Vec::new(), ghost: false }
    }

    #[test]
    fn export_lines() {
        assert_eq!(line(&entry(5)), "[5] ada in r deleted: \"hi\"");
    }

    #[test]
    fn times_read_as_dates() {
        assert_eq!(when_text(0), "1970-01-01 00:00");
        assert_eq!(when_text(1_795_000_000_000), "2026-11-18 11:06");
    }

    #[test]
    fn the_log_window_stays_inside_the_tree_cap() {
        let mut log: Vec<Entry> = (0..300).map(|n| entry(n)).collect();
        for (n, item) in log.iter_mut().enumerate() {
            item.kind = if n % 2 == 0 { "edited".into() } else { "deleted".into() };
            item.ghost = n % 3 == 0;
            item.said.files = vec!["a.png".into()];
        }
        let avatars = HashMap::new();
        let place = |_: &str| String::new();
        let view = LogView { filter: "", newest: true, shown: 400, avatars: &avatars, place: &place };
        let tree = log_tree(&log, &view);
        assert!(nodes(&tree) <= 256, "{}", nodes(&tree));
        assert!(tree.to_string().contains("Load more"));
        let empty = log_tree(&[], &view).to_string();
        assert!(empty.contains("Empty eh"), "{empty}");
    }

    #[test]
    fn trimming_by_count_and_days() {
        let day = 86_400_000;
        let mut log = vec![entry(0), entry(9 * day), entry(10 * day)];
        trim(&mut log, 10, 2 * 1440, 10 * day + 1, None);
        assert_eq!(log.len(), 2);
        let mut spared = vec![entry(0), entry(10 * day)];
        trim(&mut spared, 10, 60, 10 * day + 1, Some("r"));
        assert_eq!(spared.len(), 2, "Preserve Current Channel keeps the open conversation's");
        trim(&mut log, 1, 0, 0, None);
        assert_eq!(log[0].when, 10 * day);
    }
}
