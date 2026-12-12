//! Sed Enhanced: `s/find/replace/` edits your last message.
//!
//! Re-implemented from the behaviour of Equicord's SedEnhanced (GPL-3.0); no
//! code of it is used. The plugin remembers your recent messages from the
//! events it sees (and one page of history when a room opens), because a send
//! hook has no time to ask.

use std::collections::HashMap;

use kit::Host;
use regex_lite::RegexBuilder;
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::event::MessageView;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const KEPT: usize = 30;

#[derive(Clone, Debug, PartialEq)]
pub struct Sed {
    pub find: String,
    pub replace: String,
    pub flags: String,
}

/// Splits `s/find/replace/flags`: the separator is one of `/ | $ # @ !`, and
/// a backslash in front of it keeps it in the text.
pub fn parse(text: &str) -> Option<Sed> {
    let text = text.trim();
    let mut chars = text.chars();
    if chars.next()? != 's' {
        return None;
    }
    let sep = chars.next().filter(|c| "/|$#@!".contains(*c))?;
    let rest: Vec<char> = chars.collect();
    let mut parts: Vec<String> = vec![String::new()];
    let mut i = 0;
    while i < rest.len() {
        let c = rest[i];
        if c == '\\' && i + 1 < rest.len() {
            let last = parts.last_mut()?;
            last.push(c);
            last.push(rest[i + 1]);
            i += 2;
            continue;
        }
        if c == sep && parts.len() < 3 {
            parts.push(String::new());
            if parts.len() == 3 {
                // What follows is the flags, if the text ends the way it should.
                let flags: String = rest[i + 1..].iter().collect();
                if flags.chars().all(|f| "rgmisudyv".contains(f)) {
                    return Some(Sed {
                        find: parts[0].clone(),
                        replace: parts[1].clone(),
                        flags,
                    });
                }
                return None;
            }
        } else {
            parts.last_mut()?.push(c);
        }
        i += 1;
    }
    // `s/find/replace` with no closing separator.
    if parts.len() == 2 {
        return Some(Sed { find: parts[0].clone(), replace: parts[1].clone(), flags: String::new() });
    }
    None
}

fn unescape_plain(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' && chars.peek().is_some_and(|n| "*?+/".contains(*n)) {
            out.push(chars.next().unwrap());
        } else {
            out.push(c);
        }
    }
    out
}

/// JavaScript's `$&` and `$1` as the regex crate writes them.
fn replacement(text: &str) -> String {
    let mut out = String::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '$' && i + 1 < chars.len() {
            match chars[i + 1] {
                '&' => {
                    out.push_str("${0}");
                    i += 2;
                    continue;
                }
                '$' => {
                    out.push_str("$$");
                    i += 2;
                    continue;
                }
                d if d.is_ascii_digit() => {
                    let mut n = String::new();
                    let mut j = i + 1;
                    while j < chars.len() && chars[j].is_ascii_digit() && n.len() < 2 {
                        n.push(chars[j]);
                        j += 1;
                    }
                    out.push_str(&format!("${{{n}}}"));
                    i = j;
                    continue;
                }
                _ => {}
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// `body` with the edit applied, or why it can't be.
pub fn apply(sed: &Sed, body: &str, regex_by_default: bool) -> Result<String, String> {
    let regex = sed.flags.contains('r') != regex_by_default;
    let all = sed.flags.contains('g');
    if !regex {
        let (find, replace) = (unescape_plain(&sed.find), unescape_plain(&sed.replace));
        if find.is_empty() {
            return Ok(body.to_owned());
        }
        return Ok(if all { body.replace(&find, &replace) } else { body.replacen(&find, &replace, 1) });
    }
    let re = RegexBuilder::new(&sed.find)
        .case_insensitive(sed.flags.contains('i'))
        .multi_line(sed.flags.contains('m'))
        .dot_matches_new_line(sed.flags.contains('s'))
        .build()
        .map_err(|why| format!("that regular expression doesn't compile: {why}"))?;
    let with = replacement(&sed.replace);
    Ok(if all { re.replace_all(body, with.as_str()).into_owned() } else { re.replace(body, with.as_str()).into_owned() })
}

#[derive(Clone, Debug)]
struct Own {
    id: String,
    body: String,
    files: bool,
}

#[derive(Default)]
struct SedEnhanced {
    host: Host,
    rooms: HashMap<String, Vec<Own>>,
    room: String,
    /// Rooms whose recent messages were asked for.
    loaded: std::collections::HashSet<String>,
}

impl SedEnhanced {
    /// Reads a room's recent messages (a plugin that starts with a room open hears
    /// `room_selected` for it first).
    fn load(&mut self, room: &str) {
        if room.is_empty() || !self.loaded.insert(room.to_owned()) {
            return;
        }
        let tag = format!("history:{room}");
        if let Some(answer) = self.host.ask(method::MESSAGES_HISTORY, json!({ "room": room, "limit": 50 }), &tag) {
            self.reply(tag, answer);
        }
    }

    fn remember(&mut self, message: &MessageView) {
        if !message.author.own || message.deleted {
            return;
        }
        let list = self.rooms.entry(message.room.clone()).or_default();
        // `body_raw` keeps mentions as `<@id>` (the timeline's `body` reads `@Name`, and an edit is
        // sent as it is, never wired back).
        let text = if message.body_raw.is_empty() { message.body.clone() } else { message.body_raw.clone() };
        let own = Own { id: message.id.clone(), body: text, files: !message.attachments.is_empty() };
        match list.iter_mut().find(|m| m.id == own.id) {
            Some(known) => *known = own,
            None => {
                list.push(own);
                if list.len() > KEPT {
                    list.remove(0);
                }
            }
        }
    }

    /// Runs the edit on the message it is for; the line to tell the person.
    fn run(&mut self, room: &str, reply_to: Option<&str>, text: &str) -> Result<String, String> {
        let sed = parse(text).ok_or_else(|| "that isn't s/find/replace/".to_owned())?;
        let list = self.rooms.entry(room.to_owned()).or_default();
        let target = match reply_to {
            Some(id) => list.iter().position(|m| m.id == id).ok_or("you can only edit your own messages")?,
            None => list.len().checked_sub(1).ok_or("no recent message of yours to edit")?,
        };
        let own = list[target].clone();
        let after = apply(&sed, &own.body, self.host.boolean("regex_by_default"))?;
        if after == own.body {
            return Ok("Nothing to change".to_owned());
        }
        if after.trim().is_empty() && !own.files {
            kit::post(method::MESSAGES_DELETE, json!({ "room": room, "message": own.id }));
            list.remove(target);
            return Ok("Deleted your message".to_owned());
        }
        kit::post(method::MESSAGES_EDIT, json!({ "room": room, "message": own.id, "body": after }));
        list[target].body = after;
        Ok("Edited your message".to_owned())
    }

    fn reply(&mut self, tag: String, answer: HostReturn) {
        let (HostReturn::Ok(Value::Array(messages)), Some(_)) = (answer, tag.strip_prefix("history:")) else { return };
        // Remembered oldest first, so the newest own message is the one edited. The page comes
        // oldest first (the timeline's order), whatever the API notes say: sorted by time to be sure.
        let mut messages: Vec<MessageView> =
            messages.into_iter().filter_map(|message| yapfast_pdk::json::from_value::<MessageView>(message).ok()).collect();
        messages.sort_by_key(|message| message.at);
        for message in &messages {
            self.remember(message);
        }
    }
}

impl Plugin for SedEnhanced {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // Read now, in activate's 2 s, not one by one inside a 16 ms decoration or a 25 ms hook.
        self.host.read_all();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        for (tag, answer) in self.host.absorb(ctx).replies {
            self.reply(tag, answer);
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        match &event {
            Event::RoomSelected(_) => {
                self.room = event.room().unwrap_or_default().to_owned();
                let room = self.room.clone();
                self.loaded.remove(&room);
                self.load(&room);
            }
            Event::MessageCreate(_) | Event::MessageUpdate(_) => {
                if let Some(message) = event.message() {
                    self.remember(&message);
                }
            }
            Event::MessageDelete(_) => {
                let id = event.payload()["id"].as_str().unwrap_or_default().to_owned();
                if let Some(room) = event.room()
                    && let Some(list) = self.rooms.get_mut(room)
                {
                    list.retain(|m| m.id != id && !id.ends_with(&m.id));
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn hook(&mut self, _ctx: &Context<'_>, hook: HookRequest) -> Result<HookOutcome> {
        let Some(draft) = hook.draft().filter(|_| hook.hook == HookKind::MessagePreSend) else {
            return Ok(HookOutcome::unchanged());
        };
        if parse(&draft.body).is_none() {
            return Ok(HookOutcome::unchanged());
        }
        let (room, reply_to, body) = (draft.room.clone(), draft.reply_to.clone(), draft.body.clone());
        Ok(match self.run(&room, reply_to.as_deref(), &body) {
            Ok(done) => HookOutcome::block(done),
            Err(why) => HookOutcome::block(why),
        })
    }

    fn command(&mut self, _ctx: &Context<'_>, command: Command) -> Result<Reply> {
        let room = command.room.clone().filter(|r| !r.is_empty()).unwrap_or_else(|| self.room.clone());
        let text = command.required_string("expression")?.to_owned();
        Ok(match self.run(&room, None, &text) {
            Ok(done) => Reply::notice(done),
            Err(why) => Reply::failed(why),
        })
    }
}

yapfast_plugin!(SedEnhanced);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parsing() {
        assert_eq!(parse("s/a/b/g"), Some(Sed { find: "a".into(), replace: "b".into(), flags: "g".into() }));
        assert_eq!(parse("s|a/b|c|"), Some(Sed { find: "a/b".into(), replace: "c".into(), flags: String::new() }));
        assert_eq!(parse("s/a\\/b/c/"), Some(Sed { find: "a\\/b".into(), replace: "c".into(), flags: String::new() }));
        assert_eq!(parse("s/a/b"), Some(Sed { find: "a".into(), replace: "b".into(), flags: String::new() }));
        assert_eq!(parse("s/a/b/x"), None);
        assert_eq!(parse("so what"), None);
        assert_eq!(parse("hello"), None);
    }

    #[test]
    fn applying() {
        let plain = Sed { find: "a.c".into(), replace: "X".into(), flags: String::new() };
        assert_eq!(apply(&plain, "a.c abc a.c", false).unwrap(), "X abc a.c");
        let all = Sed { flags: "g".into(), ..plain.clone() };
        assert_eq!(apply(&all, "a.c abc a.c", false).unwrap(), "X abc X");
        let re = Sed { find: "(\\w)(\\d)".into(), replace: "$2$1".into(), flags: "rg".into() };
        assert_eq!(apply(&re, "a1 b2", false).unwrap(), "1a 2b");
        assert_eq!(apply(&re, "a1 b2", true).unwrap(), "a1 b2", "r now means plain text");
        let bad = Sed { find: "(".into(), replace: String::new(), flags: "r".into() };
        assert!(apply(&bad, "x", false).is_err());
    }
}
