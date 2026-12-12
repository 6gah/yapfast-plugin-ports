//! Keyword Notify: a toast when a message matches one of the person's keywords.
//!
//! Re-implemented from the behaviour of Equicord's KeywordNotify; no code of it
//! is used. The original keeps matches in an Inbox tab; Yapfast has no place
//! for a plugin's tab there, so the log is the `/keyword-log` command.

use kit::{Host, settings, ui};
use regex_lite::RegexBuilder;
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::event::MessageView;
use yapfast_pdk::json::json;
use yapfast_pdk::prelude::*;

mod editor;
mod stack;
use editor::{Edit, Editor, plain};
use stack::{Shown, Stack};

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const KEEP_MS: u64 = 5500;

#[derive(Default)]
struct Keywords {
    host: Host,
    stack: Stack,
    open: String,
    waiting: Vec<(MessageView, String)>,
    /// The keywords with their patterns, until the list changes.
    compiled: Option<Vec<(Keyword, regex_lite::Regex)>>,
    editor: Editor,
    /// Names of authors seen, by snowflake, to read a mention of them.
    names: std::collections::HashMap<String, String>,
}

/// A message's text as a person reads it: `<@id>` as `@Name` (or `@user`),
/// `<@&id>` as `@role`, `<#id>` as `#channel`, `<:name:id>` as `:name:`, `<t:unix:style>` as a UTC date.
pub fn readable(text: &str, names: &std::collections::HashMap<String, String>) -> String {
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
        } else if let Some(stamp) = inside.strip_prefix("t:") {
            stamp.split(':').next().filter(|unix| digits(unix)).map(|_| "a time".to_owned())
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

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Keyword {
    /// A regular expression, as the original takes every keyword.
    pub find: String,
    pub ignore_case: bool,
    pub ignore_bots: bool,
    /// Channel, user or server IDs.
    pub whitelist: Vec<String>,
    pub blacklist: Vec<String>,
    /// The whitelist wins when a message is on both.
    pub whitelist_first: bool,
}

impl Keyword {
    /// Whether the keyword matches `body`, said in `room`
    /// (`discord:<server>:<channel>`) by `author`.
    pub fn matches(&self, body: &str, room: &str, author: &str, bot: bool) -> bool {
        self.pattern().is_some_and(|pattern| self.matches_with(&pattern, body, room, author, bot))
    }

    /// The keyword as a pattern, built once per change of the list; none
    /// when it isn't one, which then matches nothing, as the original's.
    pub fn pattern(&self) -> Option<regex_lite::Regex> {
        RegexBuilder::new(&self.find).case_insensitive(self.ignore_case).build().ok()
    }

    /// Whether `pattern`, this keyword's, matches `body` said in `room` by
    /// `author`, by the original's rules for its two lists.
    pub fn matches_with(&self, pattern: &regex_lite::Regex, body: &str, room: &str, author: &str, bot: bool) -> bool {
        if self.find.is_empty() {
            return false;
        }
        let mut parts = room.split(':').skip(1);
        let (server, channel) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
        let author = &plain(author);
        let on = |ids: &[String]| ids.iter().any(|id| id == channel || id == author || (id == server && server != "@me"));
        let (white, black) = (on(&self.whitelist), on(&self.blacklist));
        if white && black {
            if !self.whitelist_first {
                return false;
            }
        } else if (!self.whitelist.is_empty() && !white) || black {
            return false;
        }
        if bot && self.ignore_bots && (self.whitelist.is_empty() || !self.whitelist.iter().any(|id| id == author)) {
            return false;
        }
        pattern.is_match(body)
    }
}

impl Keywords {
    /// The open conversation: the last one selected (a plugin that starts with one
    /// open hears of it first, with `start: true`).
    fn open_room(&mut self) -> String {
        self.open.clone()
    }

    fn keywords(&self) -> Vec<Keyword> {
        let ids = |list: &[editor::Named]| -> Vec<String> { list.iter().map(|named| plain(&named.id)).collect() };
        self.editor
            .entries
            .iter()
            .map(|entry| Keyword {
                find: entry.find.clone(),
                ignore_case: entry.ignore_case,
                ignore_bots: entry.ignore_bots,
                whitelist: ids(&entry.whitelist),
                blacklist: ids(&entry.blacklist),
                whitelist_first: entry.whitelist_first,
            })
            .collect()
    }

    /// The settings page: Amount To Keep, the Keywords editor, then the
    /// port's own rows.
    fn page(&self) {
        let mut rows = vec![ui::row([ui::settings_form(&["log_size"])])];
        rows.extend(self.editor.rows());
        rows.push(ui::row([ui::settings_form(&["skip_open", "also_system"])]));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn arrived(&mut self, message: MessageView) {
        let name = message.author.display_name.clone().unwrap_or_else(|| message.author.name.clone());
        self.editor.seen(&message.author.id, &name, message.author.avatar.as_deref().unwrap_or_default());
        if let Some(id) = kit::text::discord_id(&message.author.id) {
            if self.names.len() < 2000 {
                self.names.insert(id.to_owned(), name.clone());
            }
        }
        if message.author.own {
            return;
        }
        if self.host.boolean("skip_open") && message.room == self.open_room() {
            return;
        }
        if self.compiled.is_none() {
            let compiled: Vec<_> = self.keywords().into_iter().filter_map(|k| k.pattern().map(|p| (k, p))).collect();
            if compiled.is_empty() {
                // Nothing to look for, or the list wasn't read in time: read again next message.
                return;
            }
            self.compiled = Some(compiled);
        }
        let Some(hit) = self
            .compiled
            .iter()
            .flatten()
            .find(|(keyword, pattern)| keyword.matches_with(pattern, &message.body, &message.room, &message.author.id, message.author.bot))
            .map(|(keyword, _)| keyword.clone())
        else {
            return;
        };
        if kit::text::is_dm(&message.room) || self.stack.room_name(&message.room).is_some() {
            self.show(&message, &hit.find);
            return;
        }
        let room = message.room.clone();
        self.waiting.push((message, hit.find));
        if let Some(answer) = self.host.ask(method::ROOMS_GET, json!({ "room": room }), &format!("room:{room}")) {
            self.reply(format!("room:{room}"), answer);
        }
    }

    fn show(&mut self, message: &MessageView, keyword: &str) {
        let who = message.author.display_name.as_deref().unwrap_or(&message.author.name);
        let room_name = self.stack.room_name(&message.room).cloned();
        let place = if kit::text::is_dm(&message.room) {
            "a DM".to_owned()
        } else {
            room_name.as_ref().map_or("a channel".to_owned(), |name| format!("#{name}"))
        };
        // A live message is Discord's raw text; the person reads words.
        let said = readable(&message.body, &self.names);
        let body = ui::clip(&said.replace('\n', " "), 140);
        let text = format!("**{who}** in {place} said `{keyword}`: {body}");
        // As Discord shows a mention: who, and where in brackets, over what
        // they said.
        let title = match room_name.filter(|_| !kit::text::is_dm(&message.room)) {
            Some(name) => format!("{who} (#{name})"),
            None => who.to_owned(),
        };
        let shown = Shown::new(message.author.avatar.as_deref(), &title, body);
        if self.host.boolean("also_system") {
            kit::post(method::NOTIFY_SEND, json!({ "text": ui::clip(&text.replace(['*', '`'], ""), 300) }));
        }
        let size = self.host.integer("log_size").max(0) as usize;
        if size > 0 {
            let mut log: Vec<String> = self.host.get("log").unwrap_or_default();
            log.push(text.clone());
            let over = log.len().saturating_sub(size);
            log.drain(..over);
            self.host.put("log", &log);
        }
        let now = kit::now_ms();
        self.stack.push(now, shown, &message.room, &message.id, 3);
        self.stack.draw(now, KEEP_MS);
    }

    fn reply(&mut self, tag: String, answer: HostReturn) {
        let Some(room) = tag.strip_prefix("room:") else { return };
        if let HostReturn::Ok(value) = answer {
            if let Some(name) = value["name"].as_str() {
                self.stack.remember_room(room, name);
            }
        }
        let (ready, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.waiting).into_iter().partition(|(m, _)| m.room == room);
        self.waiting = rest;
        for (message, keyword) in ready {
            self.show(&message, &keyword);
        }
    }
}

impl Plugin for Keywords {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // The old manifest list's rows, typed ids and all, moved once.
        settings::migrate(&mut self.host, "keywords", "entries", |old| editor::from_rows(&old).and_then(|entries| yapfast_pdk::json::to_value(entries).ok()));
        self.editor.load(&self.host);
        self.page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let mut redraw = false;
        for (tag, answer) in answers.replies {
            if self.editor.answered(&tag, &answer) {
                redraw = true;
            } else {
                self.reply(tag, answer);
            }
        }
        if redraw {
            self.page();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        match &event {
            Event::RoomSelected(_) => self.open = event.room().unwrap_or_default().to_owned(),
            Event::MessageCreate(_) => {
                if let Some(message) = event.message() {
                    self.arrived(message);
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn command(&mut self, _ctx: &Context<'_>, _command: Command) -> Result<Reply> {
        let log: Vec<String> = self.host.get("log").unwrap_or_default();
        if log.is_empty() {
            return Ok(Reply::notice("Nothing has matched your keywords yet."));
        }
        // The newest first, as many as one notice holds.
        let mut text = String::new();
        for line in log.iter().rev() {
            let line = format!("- {line}\n");
            if text.len() + line.len() > 1900 {
                break;
            }
            text.push_str(&line);
        }
        Ok(Reply::notice(text.trim_end().to_owned()))
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Widget { slot, id, value, .. } if slot == "settings.page" => {
                if id == "#opened" {
                    self.editor.refresh(&mut self.host);
                    return self.page();
                }
                match self.editor.input(&id, &value) {
                    Edit::None => {}
                    Edit::Redraw => self.page(),
                    Edit::Typed => {
                        self.editor.save(&mut self.host);
                        self.compiled = None;
                    }
                    Edit::Changed => {
                        self.editor.save(&mut self.host);
                        self.compiled = None;
                        self.page();
                    }
                }
            }
            Input::Widget { id, .. } => {
                self.stack.open(&id);
            }
            Input::Dismissed { .. } => self.stack.clear(),
            _ => {}
        }
    }
}

yapfast_plugin!(Keywords);

#[cfg(test)]
mod tests {
    use super::*;

    fn word(find: &str) -> Keyword {
        Keyword { find: find.into(), ignore_bots: true, ..Keyword::default() }
    }

    #[test]
    fn every_keyword_is_a_pattern_and_case_counts_unless_ignored() {
        assert!(!word("cat").matches("The CAT sat", "discord:1:2", "7", false), "the original matches case by default");
        let loose = Keyword { ignore_case: true, ..word("cat") };
        assert!(loose.matches("The CAT sat", "discord:1:2", "7", false));
        assert!(word(r"c[a-z]t\b").matches("a cut", "discord:1:2", "7", false));
        assert!(word("a.b").matches("axb", "discord:1:2", "7", false), "a keyword is a regular expression");
        assert!(!word("(").matches("(", "discord:1:2", "7", false), "a broken pattern matches nothing");
    }

    #[test]
    fn bots_and_the_two_lists() {
        assert!(!word("x").matches("x", "discord:1:2", "7", true), "bots are ignored by default");
        let bot_listed = Keyword { whitelist: vec!["7".into()], ..word("x") };
        assert!(bot_listed.matches("x", "discord:1:2", "7", true), "a whitelisted bot still counts");
        let only = Keyword { whitelist: vec!["2".into()], ..word("x") };
        assert!(only.matches("x", "discord:1:2", "7", false));
        assert!(!only.matches("x", "discord:1:3", "7", false));
        let never = Keyword { blacklist: vec!["1".into()], ..word("x") };
        assert!(!never.matches("x", "discord:1:2", "7", false));
        let person = Keyword { blacklist: vec!["7".into()], ..word("x") };
        assert!(!person.matches("x", "discord:1:2", "7", false), "a user ID counts on a list");
        let both = Keyword { whitelist: vec!["2".into()], blacklist: vec!["1".into()], ..word("x") };
        assert!(!both.matches("x", "discord:1:2", "7", false), "the blacklist wins by default");
        let white_first = Keyword { whitelist_first: true, ..both };
        assert!(white_first.matches("x", "discord:1:2", "7", false));
    }
}
