//! Message Link Tooltip: what a linked Discord message says, on hover.
//!
//! Re-implemented from the behaviour of Equicord's MessageLinkTooltip
//! (GPL-3.0); no code of it is used. A decoration's `tooltips` put a line over
//! a link the message has, so each link to a Discord message gets the linked
//! message as one line: who wrote it, where, when, its text and its files. A
//! decoration is answered at once, so the linked message has to be held: the
//! open conversation's, and any other the account can read, fetched with
//! `messages.get` and drawn when it lands (`ui.redecorate`).

use std::collections::{HashMap, HashSet, VecDeque};

use kit::{Decorate, DecorateRequest, Decoration, Host, Tooltip, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::event::MessageView;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// Messages held for their tooltips, the newest kept.
const HELD: usize = 2000;
/// Linked messages asked for in one go. They are asked from a timer, never
/// inside a decoration: `messages.get` waits for its answer, and a decoration
/// has 16 ms.
const FETCHES: usize = 8;

/// A link to a Discord message, as the message's text says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    /// The address exactly as written, which is what a tooltip names.
    pub url: String,
    /// The Yapfast room, `discord:<server or @me>:<channel>`.
    pub room: String,
    pub server: String,
    pub message: String,
}

/// The web addresses a text holds, cut where Yapfast cuts them when it makes
/// them links: at a space or `<>"`, without a sentence's punctuation or a
/// bracket it was written in.
pub fn addresses(text: &str) -> Vec<&str> {
    let lower = text.to_ascii_lowercase();
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(offset) = lower[from..].find("http") {
        let start = from + offset;
        let scheme = ["https://", "http://"].into_iter().find(|scheme| lower[start..].starts_with(scheme));
        let in_word = text[..start].chars().next_back().is_some_and(char::is_alphanumeric);
        let Some(scheme) = scheme.filter(|_| !in_word) else {
            from = start + 4;
            continue;
        };
        let length = text[start..].find(|c: char| c.is_whitespace() || c.is_control() || matches!(c, '<' | '>' | '"')).unwrap_or(text.len() - start);
        let mut end = start + length;
        let count = |slice: &str, wanted: char| slice.matches(wanted).count();
        while let Some(last) = text[start..end].chars().next_back() {
            let slice = &text[start..end];
            if matches!(last, '.' | ',' | ':' | ';' | '!' | '?' | '\'' | '*' | '~' | '|')
                || (last == ')' && count(slice, '(') < count(slice, ')'))
                || (last == ']' && count(slice, '[') < count(slice, ']'))
            {
                end -= last.len_utf8();
            } else {
                break;
            }
        }
        if end > start + scheme.len() {
            found.push(&text[start..end]);
        }
        from = end.max(start + scheme.len());
    }
    found
}

/// The links to Discord messages a text holds, once each.
pub fn links(body: &str) -> Vec<Link> {
    let mut out: Vec<Link> = Vec::new();
    for url in addresses(body) {
        let lower = url.to_ascii_lowercase();
        let rest = ["https://discord.com/channels/", "https://canary.discord.com/channels/", "https://ptb.discord.com/channels/", "https://discordapp.com/channels/", "https://www.discord.com/channels/"]
            .iter()
            .find(|prefix| lower.starts_with(*prefix))
            .map(|prefix| &url[prefix.len()..]);
        let Some(rest) = rest else { continue };
        let parts: Vec<&str> = rest.split(['/', '?', '#']).collect();
        if parts.len() < 3 || !(parts[0] == "@me" || kit::text::is_snowflake(parts[0])) || !kit::text::is_snowflake(parts[1]) || !kit::text::is_snowflake(parts[2]) {
            continue;
        }
        if out.iter().any(|link| link.url == url) {
            continue;
        }
        out.push(Link { url: url.to_owned(), room: format!("discord:{}:{}", parts[0], parts[1]), server: parts[0].to_owned(), message: parts[2].to_owned() });
    }
    out
}

/// A message's id without its `d:`.
fn bare(id: &str) -> &str {
    kit::text::discord_id(id).unwrap_or(id)
}

/// Text as one line a tooltip may carry: breaks and control characters
/// become spaces, characters that hide or turn text are dropped, and runs of
/// space are one.
pub fn one_line(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    for (at, &c) in chars.iter().enumerate() {
        if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') {
            out.push(' ');
            continue;
        }
        let joins = c == '\u{200D}' && at > 0 && at + 1 < chars.len() && !chars[at - 1].is_ascii() && !chars[at + 1].is_ascii();
        if invisible(c) && !joins {
            continue;
        }
        out.push(c);
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn invisible(c: char) -> bool {
    matches!(
        c,
        '\u{00AD}' | '\u{034F}' | '\u{061C}' | '\u{115F}' | '\u{1160}' | '\u{17B4}' | '\u{17B5}' | '\u{180E}'
            | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{206F}'
            | '\u{3164}' | '\u{FEFF}' | '\u{FFA0}' | '\u{FFF9}'..='\u{FFFB}' | '\u{E0000}'..='\u{E007F}'
    )
}

/// At most `most` characters, cut with an ellipsis.
pub fn clip(text: &str, most: usize) -> String {
    kit::ui::clip(text, most.max(1))
}

/// A Unix time in milliseconds as `12 Jan 2026, 14:03`, `offset` minutes east.
pub fn when(at_ms: u64, offset: i64) -> String {
    let seconds = (at_ms / 1000) as i64 + offset * 60;
    let days = seconds.div_euclid(86_400);
    let of_day = seconds.rem_euclid(86_400);
    // Howard Hinnant's days-to-civil.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    format!("{day} {} {year}, {:02}:{:02}", MONTHS[(month - 1) as usize], of_day / 3600, of_day % 3600 / 60)
}

/// What the tooltip says about a message, from the parts the settings ask for.
#[derive(Clone, Debug, Default)]
pub struct Shape {
    pub length: usize,
    pub author: bool,
    pub place: Option<String>,
    pub time: Option<String>,
    pub attachments: bool,
}

/// A message's text as a person reads it. A message another channel gave us
/// is Discord's own text (`<@id>`, `<@&id>`, `<#id>`, `<:name:id>`,
/// `<t:unix:style>`); the open channel's is already readable. Mentions of
/// someone whose name was seen read as that name, else `@user`.
pub fn readable(text: &str, names: &HashMap<String, String>, time: impl Fn(i64) -> String) -> String {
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
        let replaced = if let Some(id) = inside.strip_prefix("@&").filter(|id| digits(id)) {
            let _ = id;
            Some("@role".to_owned())
        } else if let Some(id) = inside.strip_prefix('@').map(|id| id.strip_prefix('!').unwrap_or(id)).filter(|id| digits(id)) {
            Some(names.get(id).map_or_else(|| "@user".to_owned(), |name| format!("@{name}")))
        } else if inside.strip_prefix('#').is_some_and(digits) {
            Some("#channel".to_owned())
        } else if let Some(emoji) = inside.strip_prefix("a:").or_else(|| inside.strip_prefix(':')) {
            emoji.split_once(':').filter(|(name, id)| !name.is_empty() && digits(id)).map(|(name, _)| format!(":{name}:"))
        } else if let Some(stamp) = inside.strip_prefix("t:") {
            stamp.split(':').next().and_then(|unix| unix.parse::<i64>().ok()).map(&time)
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

/// The tooltip's line for `message`.
pub fn describe(message: &MessageView, shape: &Shape) -> String {
    let mut head = Vec::new();
    if let Some(place) = &shape.place {
        head.push(one_line(place));
    }
    if let Some(time) = &shape.time {
        head.push(time.clone());
    }
    let mut line = String::new();
    if !head.is_empty() {
        line.push_str(&format!("[{}] ", head.join(" · ")));
    }
    if shape.author {
        let name = message.author.display_name.clone().filter(|name| !name.trim().is_empty()).unwrap_or(message.author.name.clone());
        let name = one_line(&name);
        if !name.is_empty() {
            line.push_str(&format!("{}: ", clip(&name, 40)));
        }
    }
    let body = one_line(&message.body);
    let mut files = String::new();
    if shape.attachments && !message.attachments.is_empty() {
        let names: Vec<String> = message.attachments.iter().map(|file| one_line(&file.name)).collect();
        files = format!("📎 {}", clip(&names.join(", "), 80));
    }
    if body.is_empty() && files.is_empty() {
        line.push_str("(no text)");
    } else {
        line.push_str(&clip(&body, shape.length));
        if !files.is_empty() {
            if !body.is_empty() {
                line.push(' ');
            }
            line.push_str(&files);
        }
    }
    clip(line.trim(), 280)
}

#[derive(Default)]
struct Tooltips {
    host: Host,
    held: HashMap<String, MessageView>,
    order: VecDeque<String>,
    /// Asked for and not answered yet.
    asked: HashSet<String>,
    /// Linked messages waiting to be asked for, as (room, message).
    wanted: VecDeque<(String, String)>,
    /// Whether the timer that asks for them is set.
    fetching: bool,
    /// Asked for and refused: deleted, or a conversation the account can't read.
    failed: HashSet<String>,
    rooms: HashMap<String, String>,
    servers: HashMap<String, String>,
    /// Names of authors seen, by snowflake, to read a mention of them.
    names: HashMap<String, String>,
    /// The open conversation, whose server needs no name.
    open: String,
    offset: i64,
}

impl Tooltips {
    fn hold(&mut self, message: MessageView) {
        let id = bare(&message.id).to_owned();
        if let Some(author) = kit::text::discord_id(&message.author.id) {
            let name = message.author.display_name.clone().filter(|name| !name.trim().is_empty()).unwrap_or(message.author.name.clone());
            if !name.is_empty() && self.names.len() < 4000 {
                self.names.insert(author.to_owned(), name);
            }
        }
        self.asked.remove(&id);
        self.failed.remove(&id);
        if self.held.insert(id.clone(), message).is_none() {
            self.order.push_back(id);
            while self.order.len() > HELD {
                if let Some(old) = self.order.pop_front() {
                    self.held.remove(&old);
                }
            }
        }
    }

    fn ask(&mut self, method: &str, payload: Value, tag: &str) {
        if let Some(answer) = self.host.ask(method, payload, tag) {
            self.reply(tag, answer);
        }
    }

    /// An answer, at once or later; whether a linked message came with it.
    fn reply(&mut self, tag: &str, answer: HostReturn) -> bool {
        if let Some(id) = tag.strip_prefix("get:") {
            return match answer {
                HostReturn::Ok(value) => match yapfast_pdk::json::from_value::<MessageView>(value) {
                    Ok(message) => {
                        self.hold(message);
                        true
                    }
                    Err(_) => {
                        self.asked.remove(id);
                        self.failed.insert(id.to_owned());
                        true
                    }
                },
                _ => {
                    self.asked.remove(id);
                    self.failed.insert(id.to_owned());
                    true
                }
            };
        }
        let HostReturn::Ok(value) = answer else { return false };
        match tag {
            "history" => {
                for message in value.as_array().cloned().unwrap_or_default() {
                    if let Ok(message) = yapfast_pdk::json::from_value::<MessageView>(message) {
                        self.hold(message);
                    }
                }
                false
            }
            "rooms" => {
                for room in value.as_array().into_iter().flatten() {
                    if let (Some(id), Some(name)) = (room["id"].as_str(), room["name"].as_str()) {
                        self.rooms.insert(id.to_owned(), name.to_owned());
                    }
                }
                false
            }
            "servers" => {
                for server in value.as_array().into_iter().flatten() {
                    if let (Some(id), Some(name)) = (server["id"].as_str(), server["name"].as_str()) {
                        self.servers.insert(id.to_owned(), name.to_owned());
                    }
                }
                true
            }
            "locale" => {
                self.offset = value["utc_offset_minutes"].as_i64().unwrap_or(0);
                false
            }
            _ => false,
        }
    }

    /// Where a linked message is: `#general`, and the server's name when it
    /// isn't the open one.
    fn place(&self, link: &Link) -> Option<String> {
        let channel = self.host.boolean("channel");
        let server = self.host.boolean("server");
        let mut parts = Vec::new();
        if channel {
            match self.rooms.get(&link.room) {
                Some(name) if link.server == "@me" => parts.push(name.clone()),
                Some(name) => parts.push(format!("#{name}")),
                None if link.server == "@me" => parts.push("a DM".to_owned()),
                None => {}
            }
        }
        let open_server = kit::text::room_parts(&self.open).map(|(server, _)| server).unwrap_or("");
        if server && link.server != "@me" && link.server != open_server {
            if let Some(name) = self.servers.get(&link.server) {
                parts.push(name.clone());
            } else {
                parts.push("another server".to_owned());
            }
        }
        (!parts.is_empty()).then(|| parts.join(" in "))
    }
}

impl Decorate for Tooltips {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        if !self.host.boolean("on_link") || (request.own && !self.host.boolean("own")) {
            return None;
        }
        let found = links(&request.body);
        if found.is_empty() {
            return None;
        }
        let shape = Shape {
            length: self.host.integer("length").clamp(20, 280) as usize,
            author: self.host.boolean("author"),
            attachments: self.host.boolean("attachments"),
            ..Shape::default()
        };
        let time = self.host.boolean("time");
        let loading = self.host.boolean("loading");
        let mut tips = Vec::new();
        for link in found.into_iter().take(16) {
            if !self.held.contains_key(&link.message) && !self.failed.contains(&link.message) && self.asked.insert(link.message.clone()) {
                self.wanted.push_back((link.room.clone(), link.message.clone()));
                if !self.fetching {
                    self.fetching = true;
                    kit::post(method::TIMERS_AFTER, json!({ "interval_ms": 50, "tag": "fetch" }));
                }
            }
            let text = match self.held.get(&link.message) {
                Some(message) => {
                    let shape = Shape { place: self.place(&link), time: time.then(|| when(message.at, self.offset)), ..shape.clone() };
                    let offset = self.offset;
                    let mut shown = message.clone();
                    shown.body = readable(&message.body, &self.names, |unix| when(unix.max(0) as u64 * 1000, offset));
                    describe(&shown, &shape)
                }
                None if self.failed.contains(&link.message) => "Yapfast can't read this message: it may be deleted, or somewhere this account can't see".to_owned(),
                None if loading => "Loading the linked message…".to_owned(),
                None => continue,
            };
            tips.push(Tooltip::link(link.url, &text));
        }
        Decoration { tooltips: tips, ..Decoration::default() }.into_answer()
    }
}

/// The settings page: the manifest's form in two groups.
fn page() {
    let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
    let mut rows = ui::group("Tooltips", [form(&["on_link", "own", "loading"])]);
    rows.extend(ui::group("What a tooltip shows", [form(&["length", "author", "channel", "server", "time", "attachments"])]));
    ui::set_slot("settings.page", ui::tree(rows));
}

impl Plugin for Tooltips {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        page();
        self.ask(method::APP_LOCALE, json!({}), "locale");
        self.ask(method::ROOMS_LIST, json!({ "limit": 1000 }), "rooms");
        self.ask(method::SERVERS_LIST, json!({}), "servers");
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let mut changed = answers.touched();
        for (tag, answer) in answers.replies {
            changed |= self.reply(&tag, answer);
        }
        if changed {
            kit::redecorate();
        }
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag != "fetch" {
            return Ok(());
        }
        self.fetching = false;
        let mut changed = false;
        for _ in 0..FETCHES {
            let Some((room, message)) = self.wanted.pop_front() else { break };
            let tag = format!("get:{message}");
            if let Some(answer) = self.host.ask(method::MESSAGES_GET, json!({ "room": room, "message": message }), &tag) {
                changed |= self.reply(&tag, answer);
            }
        }
        if !self.wanted.is_empty() {
            self.fetching = true;
            kit::post(method::TIMERS_AFTER, json!({ "interval_ms": 50, "tag": "fetch" }));
        }
        if changed {
            kit::redecorate();
        }
        Ok(())
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        match &event {
            Event::RoomSelected(_) => {
                self.open = event.room().unwrap_or_default().to_owned();
                self.ask(method::ROOMS_LIST, json!({ "limit": 1000 }), "rooms");
                let room = self.open.clone();
                self.ask(method::MESSAGES_HISTORY, json!({ "room": room, "limit": 100 }), "history");
            }
            Event::MessageCreate(_) | Event::MessageUpdate(_) => {
                if let Some(message) = event.message() {
                    let linked = self.held.contains_key(bare(&message.id));
                    self.hold(message);
                    // An edit of a message someone links to changes its tooltip.
                    if linked && matches!(event, Event::MessageUpdate(_)) {
                        kit::redecorate();
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
}

yapfast_plugin!(Tooltips);
kit::export!(decorate: Tooltips);

#[cfg(test)]
mod tests {
    use super::*;

    const G: &str = "111111111111111111";
    const C: &str = "222222222222222222";
    const M: &str = "333333333333333333";

    #[test]
    fn finds_message_links_as_written() {
        let body = format!("see https://discord.com/channels/{G}/{C}/{M}. and <https://ptb.discord.com/channels/@me/{C}/{M}> or [this](https://canary.discord.com/channels/{G}/{C}/{M}?x=1) https://discord.com/channels/{G}/{C}");
        let found = links(&body);
        assert_eq!(found.len(), 3);
        assert_eq!(found[0].url, format!("https://discord.com/channels/{G}/{C}/{M}"));
        assert_eq!(found[0].room, format!("discord:{G}:{C}"));
        assert_eq!(found[1].room, format!("discord:@me:{C}"));
        assert_eq!(found[2].url, format!("https://canary.discord.com/channels/{G}/{C}/{M}?x=1"));
        assert!(links("https://example.com/channels/1/2/3 xhttps://discord.com/channels/").is_empty());
    }

    #[test]
    fn a_line_that_a_tooltip_takes() {
        assert_eq!(one_line("a\nb\u{202E}c  d\u{200B}"), "a bc d");
        assert_eq!(one_line("👨\u{200D}👩"), "👨\u{200D}👩");
        assert_eq!(when(1_767_225_600_000, 0), "1 Jan 2026, 00:00");
        assert_eq!(when(1_767_225_600_000, -60), "31 Dec 2025, 23:00");
        assert_eq!(when(951_782_400_000, 0), "29 Feb 2000, 00:00");
    }

    #[test]
    fn raw_discord_text_reads_as_words() {
        let names = HashMap::from([("1206166457415639041".to_owned(), "Ada".to_owned())]);
        let time = |unix: i64| format!("T{unix}");
        assert_eq!(
            readable("hi <@1206166457415639041> <@!1206166457415639042> <@&1300000000000000005> <#1300000000000000002> <:wave:15> <a:dance:16> <t:1767225600:R> <b> 1 < 2", &names, time),
            "hi @Ada @user @role #channel :wave: :dance: T1767225600 <b> 1 < 2"
        );
        assert_eq!(readable("already @Ada in #general", &names, time), "already @Ada in #general");
    }

    #[test]
    fn describes_a_message() {
        let message: MessageView = yapfast_pdk::json::from_value(json!({
            "id": "d:3", "room": "discord:1:2", "body": "hello\nthere world", "at": 0,
            "author": { "id": "5", "name": "ada", "display_name": "Ada" },
            "attachments": [{ "id": "a", "name": "cat.png", "bytes": 1, "media": "discord://x" }]
        }))
        .unwrap();
        let shape = Shape { length: 200, author: true, place: Some("#general".into()), time: None, attachments: true };
        assert_eq!(describe(&message, &shape), "[#general] Ada: hello there world 📎 cat.png");
        let short = Shape { length: 5, author: false, place: None, time: None, attachments: false };
        assert_eq!(describe(&message, &short), "hell…");
    }
}
