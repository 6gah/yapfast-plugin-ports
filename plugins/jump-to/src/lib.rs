//! Jump To: first and last messages of a conversation, and of one person in it.
//!
//! Re-implemented from the behaviour of Vencord's JumpToTop (a header button, Vendicated's Kaerion) and
//! Equicord's JumpTo (channel, thread, group chat and user menus, a message menu that finds a person's first
//! and last message; GPL-3.0-or-later, Samwich and thororen); no code of them is used. The first message is
//! asked of Discord with `messages.history` `after: "0"` (host-r19), the last as the newest page's last
//! message, and a person's by `messages.search` (`from:<id>`, newest first).

use kit::Host;
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// What a jump is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    First,
    Last,
}

/// The id of the message a history page's end names: the first page's first message, the newest page's last.
pub fn pick(page: &Value, which: Which) -> Option<String> {
    let list = page.as_array()?;
    let message = match which {
        Which::First => list.first(),
        Which::Last => list.last(),
    }?;
    message["id"].as_str().filter(|id| !id.is_empty()).map(str::to_owned)
}

/// A search answer's hit: `hits` come newest first.
pub fn pick_hit(answer: &Value, which: Which) -> Option<String> {
    let hits = answer["hits"].as_array()?;
    let hit = match which {
        Which::First => hits.last(),
        Which::Last => hits.first(),
    }?;
    hit["message"].as_str().filter(|id| !id.is_empty()).map(str::to_owned)
}

#[derive(Default)]
struct JumpTo {
    host: Host,
}

impl JumpTo {
    fn jump(&self, room: &str, message: &str) {
        kit::post(method::MESSAGES_JUMP_TO, json!({ "room": room, "message": message }));
    }

    /// The conversation a menu row is about: the room itself for a channel, thread or group chat, the open
    /// conversation for a DM's person and for the header.
    fn room_of(&self, ctx: &Context<'_>, target: &str) -> Option<String> {
        if target.starts_with("discord:") {
            return Some(target.to_owned());
        }
        ctx.room().map(str::to_owned).or_else(|| match yapfast_pdk::call::send(method::ROOMS_SELECTED, json!({})) {
            Ok(HostReturn::Ok(view)) => view["id"].as_str().or_else(|| view["room"].as_str()).map(str::to_owned),
            _ => None,
        })
    }

    fn go(&mut self, room: &str, which: Which) {
        let payload = match which {
            Which::First => json!({ "room": room, "after": "0", "limit": 1 }),
            Which::Last => json!({ "room": room, "limit": 1 }),
        };
        let tag = format!("{}:{room}", if which == Which::First { "first" } else { "last" });
        if let Some(answer) = self.host.ask(method::MESSAGES_HISTORY, payload, &tag) {
            self.arrived(&tag, &answer);
        }
    }

    /// Someone's first or last message in `room`, by Discord's search.
    fn go_person(&mut self, room: &str, message: &str, which: Which) {
        let author = match yapfast_pdk::call::send(method::MESSAGES_GET, json!({ "room": room, "message": message })) {
            Ok(HostReturn::Ok(view)) => view["author"]["id"].as_str().map(|id| kit::text::person_id(id).to_owned()),
            _ => None,
        };
        let Some(author) = author.filter(|id| !id.is_empty()) else {
            return kit::ui::toast("Couldn't tell who wrote that message");
        };
        let tag = format!("person:{}:{author}:{room}", if which == Which::First { "first" } else { "last" });
        if let Some(answer) = self.host.ask(method::MESSAGES_SEARCH, json!({ "place": room, "query": format!("from:{author}") }), &tag) {
            self.arrived(&tag, &answer);
        }
    }

    fn arrived(&mut self, tag: &str, answer: &HostReturn) {
        let (kind, rest) = tag.split_once(':').unwrap_or((tag, ""));
        let HostReturn::Ok(value) = answer else {
            return kit::ui::toast("Couldn't reach Discord for that message");
        };
        match kind {
            "first" | "last" => {
                let which = if kind == "first" { Which::First } else { Which::Last };
                match pick(value, which) {
                    Some(message) => self.jump(rest, &message),
                    None => kit::ui::toast("There are no messages here"),
                }
            }
            "person" => {
                // person:<first|last>:<author>:<room>
                let mut parts = rest.splitn(3, ':');
                let which = if parts.next() == Some("first") { Which::First } else { Which::Last };
                let _author = parts.next();
                let room = parts.next().unwrap_or_default();
                let total = value["total"].as_u64().unwrap_or(0);
                if total == 0 {
                    return kit::ui::toast("No messages found from this person in this conversation");
                }
                // The oldest hit is the last of all `total`: ask for the page it is on.
                if which == Which::First && total > value["hits"].as_array().map_or(0, |hits| hits.len() as u64) {
                    let author = tag.split(':').nth(2).unwrap_or_default();
                    let again = format!("personend:{author}:{room}");
                    if let Some(answer) = self.host.ask(method::MESSAGES_SEARCH, json!({ "place": room, "query": format!("from:{author}"), "offset": total - 1 }), &again) {
                        self.arrived(&again, &answer);
                    }
                    return;
                }
                match pick_hit(value, which) {
                    Some(message) => self.jump(room, &message),
                    None => kit::ui::toast("No messages found from this person in this conversation"),
                }
            }
            "personend" => {
                let room = rest.split_once(':').map(|(_, room)| room).unwrap_or_default();
                match pick_hit(value, Which::First) {
                    Some(message) => self.jump(room, &message),
                    None => kit::ui::toast("No messages found from this person in this conversation"),
                }
            }
            _ => {}
        }
    }
}

impl Plugin for JumpTo {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        for (tag, answer) in answers.replies {
            self.arrived(&tag, &answer);
        }
    }

    fn input(&mut self, ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } => match action.as_str() {
                "first" | "last" => {
                    if let Some(room) = self.room_of(ctx, &target) {
                        self.go(&room, if action == "first" { Which::First } else { Which::Last });
                    }
                }
                "first-user" | "last-user" => {
                    if let Some(room) = self.room_of(ctx, "") {
                        self.go_person(&room, &target, if action == "first-user" { Which::First } else { Which::Last });
                    }
                }
                _ => {}
            },
            Input::Keybind { action } if action == "first" || action == "last" => {
                if let Some(room) = self.room_of(ctx, "") {
                    self.go(&room, if action == "first" { Which::First } else { Which::Last });
                }
            }
            _ => {}
        }
    }
}

yapfast_plugin!(JumpTo);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_parses() {
        let manifest: Value = yapfast_pdk::json::from_str(super::MANIFEST).expect("the manifest is JSON");
        assert!(manifest["settings"].is_array());
    }

    #[test]
    fn a_page_gives_its_ends() {
        let page = json!([{ "id": "d:1" }, { "id": "d:2" }, { "id": "d:3" }]);
        assert_eq!(pick(&page, Which::First).as_deref(), Some("d:1"));
        assert_eq!(pick(&page, Which::Last).as_deref(), Some("d:3"));
        assert_eq!(pick(&json!([]), Which::First), None);
        assert_eq!(pick(&json!({}), Which::Last), None);
    }

    #[test]
    fn search_hits_come_newest_first() {
        let answer = json!({ "total": 3, "hits": [{ "message": "d:9" }, { "message": "d:5" }, { "message": "d:2" }] });
        assert_eq!(pick_hit(&answer, Which::Last).as_deref(), Some("d:9"));
        assert_eq!(pick_hit(&answer, Which::First).as_deref(), Some("d:2"));
        assert_eq!(pick_hit(&json!({ "total": 0, "hits": [] }), Which::Last), None);
    }
}
