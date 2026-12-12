//! Universal Mention: mention anyone this plugin has seen, in any channel.
//!
//! Re-implemented from the behaviour of Equicord's UniversalMention (GPL-3.0);
//! no code of it is used. People are remembered from the messages Yapfast
//! tells the plugin about; `/mention` finds one by name or id, and a typed
//! `@<id>` becomes `<@id>` on its way out.

use std::collections::BTreeMap;

use kit::{Host, text};
use yapfast_pdk::json::json;
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct Universal {
    host: Host,
    /// id -> name
    people: Option<BTreeMap<String, String>>,
    dirty: u32,
}

/// `@123456789012345678` turned into `<@123456789012345678>`; `None` when none.
pub fn mentions(body: &str) -> Option<String> {
    let mut out = String::with_capacity(body.len());
    let chars: Vec<(usize, char)> = body.char_indices().collect();
    let mut i = 0;
    let mut changed = false;
    let mut last = 0;
    while i < chars.len() {
        let (at, c) = chars[i];
        let before_ok = at == 0 || chars[i - 1].1.is_whitespace() || matches!(chars[i - 1].1, '(' | '[');
        if c == '@' && before_ok {
            let digits: String = chars[i + 1..].iter().map(|(_, c)| *c).take_while(char::is_ascii_digit).collect();
            if text::is_snowflake(&digits) {
                let end = at + 1 + digits.len();
                let after_ok = body[end..].chars().next().is_none_or(|c| !c.is_alphanumeric());
                if after_ok {
                    out.push_str(&body[last..at]);
                    out.push_str(&kit::text::user_mention(&digits).unwrap_or_else(|| format!("<@{digits}>")));
                    last = end;
                    changed = true;
                    i += 1 + digits.len();
                    continue;
                }
            }
        }
        i += 1;
    }
    out.push_str(&body[last..]);
    changed.then_some(out)
}

/// People whose name contains `query` (or whose id is it), best matches first.
pub fn find(people: &BTreeMap<String, String>, query: &str) -> Vec<(String, String)> {
    let query = query.trim().trim_start_matches('@').to_lowercase();
    if query.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<(u8, String, String)> = people
        .iter()
        .filter_map(|(id, name)| {
            let lower = name.to_lowercase();
            let rank = if *id == query || lower == query {
                0
            } else if lower.starts_with(&query) {
                1
            } else if lower.contains(&query) {
                2
            } else {
                return None;
            };
            Some((rank, id.clone(), name.clone()))
        })
        .collect();
    found.sort();
    found.into_iter().map(|(_, id, name)| (id, name)).collect()
}

impl Universal {
    fn people(&mut self) -> &mut BTreeMap<String, String> {
        if self.people.is_none() {
            self.people = Some(self.host.get("people").unwrap_or_default());
        }
        self.people.as_mut().expect("loaded above")
    }

    fn remember(&mut self, id: &str, name: &str) {
        let most = self.host.integer("most").max(100) as usize;
        let people = self.people();
        if people.get(id).is_some_and(|known| known == name) {
            return;
        }
        people.insert(id.to_owned(), name.to_owned());
        while people.len() > most {
            let first = people.keys().next().cloned();
            if let Some(first) = first {
                people.remove(&first);
            }
        }
        self.dirty += 1;
        if self.dirty >= 5 {
            self.save();
        }
    }

    fn save(&mut self) {
        self.dirty = 0;
        let people = self.people().clone();
        self.host.put("people", &people);
    }
}

impl Plugin for Universal {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // A hook has 25 ms: the settings it reads are read now.
        self.host.read_all();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        self.host.absorb(ctx);
    }

    fn deactivate(&mut self, _ctx: &Context<'_>) -> Result<Option<String>> {
        if self.dirty > 0 {
            self.save();
        }
        Ok(None)
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if !self.host.boolean("remember") {
            return Ok(());
        }
        if let (Event::MessageCreate(_), Some(message)) = (&event, event.message()) {
            if self.host.boolean("dm_only") && !text::is_dm(&message.room) {
                return Ok(());
            }
            let name = message.author.display_name.clone().unwrap_or(message.author.name.clone());
            // Live events name an author by snowflake already; normalised so a
            // `discord:<snowflake>` could never reach a mention.
            let id = text::discord_id(&message.author.id).unwrap_or(&message.author.id).to_owned();
            self.remember(&id, &name);
        }
        Ok(())
    }

    fn hook(&mut self, _ctx: &Context<'_>, hook: HookRequest) -> Result<HookOutcome> {
        let Some(draft) = hook.draft().filter(|_| self.host.boolean("raw_ids")) else {
            return Ok(HookOutcome::unchanged());
        };
        match mentions(&draft.body) {
            Some(body) => Ok(HookOutcome::changed_draft(Draft { body, ..draft.clone() })),
            None => Ok(HookOutcome::unchanged()),
        }
    }

    fn command(&mut self, _ctx: &Context<'_>, command: Command) -> Result<Reply> {
        let who = command.required_string("who")?.trim().to_owned();
        let id = who.trim_start_matches("<@").trim_end_matches('>').trim_start_matches(['@', '!']);
        let (id, name) = if text::is_snowflake(id) {
            let name = self.people().get(id).cloned().unwrap_or_else(|| id.to_owned());
            (id.to_owned(), name)
        } else {
            let found = find(self.people(), &who);
            match found.len() {
                0 => return Ok(Reply::failed(format!("Nobody called {who} has been seen yet"))),
                1 => found[0].clone(),
                _ => {
                    let top: Vec<String> = found.iter().take(5).map(|(id, name)| format!("{name} ({id})")).collect();
                    return Ok(Reply::notice(format!("More than one: {}. Run it again with an id.", top.join(", "))));
                }
            }
        };
        let room = command.room.clone().unwrap_or_default();
        kit::post(method::COMPOSER_INSERT, json!({ "room": room, "text": format!("{} ", kit::text::user_mention(&id).unwrap_or_else(|| format!("<@{id}>"))) }));
        Ok(Reply::notice(format!("Mentioning {name}")))
    }
}

yapfast_plugin!(Universal);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_become_mentions() {
        assert_eq!(mentions("hi @123456789012345678!").as_deref(), Some("hi <@123456789012345678>!"));
        assert_eq!(mentions("a@123456789012345678"), None);
        assert_eq!(mentions("@12345"), None);
        assert_eq!(mentions("<@123456789012345678>"), None);
        assert_eq!(mentions("@123456789012345678 and @223456789012345678").unwrap().matches("<@").count(), 2);
    }

    #[test]
    fn people_are_found_by_name_best_first() {
        let mut people = BTreeMap::new();
        people.insert("1".to_owned(), "Ada Lovelace".to_owned());
        people.insert("2".to_owned(), "adam".to_owned());
        people.insert("3".to_owned(), "Grace".to_owned());
        let found = find(&people, "ada");
        assert_eq!(found[0].0, "1", "ties go by id");
        assert_eq!(found.len(), 2);
        assert_eq!(find(&people, "@grace")[0].1, "Grace");
        assert!(find(&people, "").is_empty());
    }
}
