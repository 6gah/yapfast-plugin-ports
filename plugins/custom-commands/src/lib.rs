//! Custom Commands: saved text sent with a command.
//!
//! Re-implemented from the behaviour of Vencord's CustomCommands (formerly
//! MessageTags, GPL-3.0); no code of it is used. Yapfast's commands are the
//! manifest's, so one `/tag` command takes the tag's name rather than each tag
//! being a command of its own.

use std::collections::BTreeMap;

use kit::{Host, field, flag};
use yapfast_pdk::json::json;
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct Tags {
    host: Host,
    room: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tag {
    pub text: String,
    pub private: bool,
}

/// `name=value; other=value` as pairs.
pub fn arguments(text: &str) -> Vec<(String, String)> {
    text.split(';')
        .filter_map(|pair| {
            let (name, value) = pair.split_once('=')?;
            Some((name.trim().to_lowercase(), value.trim().to_owned()))
        })
        .collect()
}

/// The tag's text with its `{{name=default}}` filled and `\n` as new lines.
pub fn fill(text: &str, given: &[(String, String)]) -> Result<String, String> {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find("{{") {
        out.push_str(&rest[..open]);
        let Some(close) = rest[open..].find("}}") else {
            out.push_str(&rest[open..]);
            rest = "";
            break;
        };
        let inside = &rest[open + 2..open + close];
        let (name, default) = match inside.split_once('=') {
            Some((name, default)) => (name.trim().to_lowercase(), Some(default.trim())),
            None => (inside.trim().to_lowercase(), None),
        };
        match given.iter().find(|(key, _)| *key == name) {
            Some((_, value)) => out.push_str(value),
            None => match default {
                Some(default) => out.push_str(default),
                None => return Err(format!("this tag needs `{name}`: /tag args:{name}=…")),
            },
        }
        rest = &rest[open + close + 2..];
    }
    out.push_str(rest);
    Ok(out.replace("\\n", "\n"))
}

/// `;;name` replaced by each tag's text, for the inline prefix.
pub fn expand(body: &str, prefix: &str, tags: &BTreeMap<String, Tag>) -> String {
    if prefix.is_empty() || !body.contains(prefix) {
        return body.to_owned();
    }
    let mut out = String::new();
    let mut rest = body;
    while let Some(at) = rest.find(prefix) {
        out.push_str(&rest[..at]);
        let after = &rest[at + prefix.len()..];
        let length = after
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
            .unwrap_or(after.len());
        let name = after[..length].to_lowercase();
        match tags.get(&name).and_then(|tag| fill(&tag.text, &[]).ok()) {
            Some(text) => out.push_str(&text),
            None => {
                out.push_str(prefix);
                out.push_str(&after[..length]);
            }
        }
        rest = &after[length..];
    }
    out.push_str(rest);
    out
}

impl Tags {
    fn open_room(&mut self) -> String {
        self.room.clone()
    }

    /// Every tag: the settings' list, then the ones made with `/tag-add`.
    fn all(&self) -> BTreeMap<String, Tag> {
        let mut all = BTreeMap::new();
        for row in self.host.rows("tags") {
            let name = field(&row, "name").to_lowercase();
            if !name.is_empty() {
                all.insert(name, Tag { text: field(&row, "text"), private: flag(&row, "private", false) });
            }
        }
        let made: BTreeMap<String, (String, bool)> = self.host.get("made").unwrap_or_default();
        for (name, (text, private)) in made {
            all.entry(name).or_insert(Tag { text, private });
        }
        all
    }
}

impl Plugin for Tags {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        self.host.absorb(ctx);
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if let Event::RoomSelected(_) = &event {
            self.room = event.room().unwrap_or_default().to_owned();
        }
        Ok(())
    }

    fn hook(&mut self, _ctx: &Context<'_>, hook: HookRequest) -> Result<HookOutcome> {
        let Some(draft) = hook.draft().filter(|_| hook.hook == HookKind::MessagePreSend) else {
            return Ok(HookOutcome::unchanged());
        };
        let body = expand(&draft.body, &self.host.string("inline"), &self.all());
        if body == draft.body {
            return Ok(HookOutcome::unchanged());
        }
        Ok(HookOutcome::changed_draft(Draft { body, ..draft.clone() }))
    }

    fn command(&mut self, _ctx: &Context<'_>, command: Command) -> Result<Reply> {
        let name = command.string("name").unwrap_or_default().trim().to_lowercase();
        match command.name.as_str() {
            "tag" => {
                let Some(tag) = self.all().remove(&name) else {
                    return Ok(Reply::failed(format!("No tag called `{name}`. /tags lists them.")));
                };
                let text = match fill(&tag.text, &arguments(command.string("args").unwrap_or_default())) {
                    Ok(text) => text,
                    Err(why) => return Ok(Reply::failed(why)),
                };
                if command.boolean("private").unwrap_or(tag.private) {
                    return Ok(Reply::notice(text));
                }
                // The room the command was typed in; else the open one.
                let room = command.room.clone().filter(|room| !room.is_empty()).unwrap_or_else(|| self.open_room());
                if room.is_empty() {
                    return Ok(Reply::failed("Open a conversation first."));
                }
                kit::post(method::MESSAGES_SEND, json!({ "room": room, "body": text }));
                Ok(Reply::None)
            }
            "tag-add" => {
                if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
                    return Ok(Reply::failed("A tag's name is letters, digits, - and _."));
                }
                let text = command.required_string("text")?.to_owned();
                let mut made: BTreeMap<String, (String, bool)> = self.host.get("made").unwrap_or_default();
                made.insert(name.clone(), (text, false));
                self.host.put("made", &made);
                Ok(Reply::notice(format!("Saved the tag `{name}`.")))
            }
            "tag-delete" => {
                let mut made: BTreeMap<String, (String, bool)> = self.host.get("made").unwrap_or_default();
                if made.remove(&name).is_none() {
                    return Ok(Reply::failed(format!(
                        "No tag `{name}` made with /tag-add; tags in settings are removed there."
                    )));
                }
                self.host.put("made", &made);
                Ok(Reply::notice(format!("Removed the tag `{name}`.")))
            }
            _ => {
                let all = self.all();
                if all.is_empty() {
                    return Ok(Reply::notice("No tags yet: /tag-add makes one."));
                }
                let names: Vec<String> = all.keys().map(|name| format!("`{name}`")).collect();
                Ok(Reply::notice(format!("Your tags: {}", names.join(", "))))
            }
        }
    }
}

yapfast_plugin!(Tags);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_fill_and_defaults() {
        let given = arguments("who=Ada; Mood = happy");
        assert_eq!(fill("hi {{who}}, {{mood=ok}}!\\nbye", &given).unwrap(), "hi Ada, happy!\nbye");
        assert_eq!(fill("{{x=7}}", &[]).unwrap(), "7");
        assert!(fill("{{x}}", &[]).is_err());
    }

    #[test]
    fn inline_expansion() {
        let mut tags = BTreeMap::new();
        tags.insert("shrug".into(), Tag { text: "¯\\_(ツ)_/¯".into(), private: false });
        assert_eq!(expand("well ;;shrug ok ;;nope", ";;", &tags), "well ¯\\_(ツ)_/¯ ok ;;nope");
        assert_eq!(expand("well ;;shrug", "", &tags), "well ;;shrug");
    }
}
