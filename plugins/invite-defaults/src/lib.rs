//! Invite Defaults: remembered defaults for new server invites, as a Quick Invite row.
//!
//! Re-implemented from the behaviour of Equicord's InviteDefaults (GPL-3.0; no code of
//! it is used). The original patches Discord's own invite dialog so it opens on the
//! saved expiry, uses and temporary membership. Yapfast's dialog is not open to
//! plugins, so the saved defaults make an invite in one click: a Quick Invite row on a
//! server's menu, its header's menu and a channel's menu (`invites.create`).

use kit::{Host, ui};
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct InviteDefaults {
    host: Host,
    /// The server a Quick Invite from a server row is for, while a refusal may still be retried.
    guild: Option<String>,
    /// The channels already tried for it.
    tried: Vec<String>,
}

/// How many channels a server row tries before it gives up.
const TRIES: usize = 3;

/// What a setting holds as a whole number: a select keeps its option's value as a string.
pub fn whole(value: &Value) -> u32 {
    match value {
        Value::String(text) => text.trim().parse().unwrap_or(0),
        Value::Number(number) => number.as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or(0),
        _ => 0,
    }
}

/// The server a room belongs to (`discord:<guild>:<channel>`), if it is one.
pub fn server_of_room(room: &str) -> Option<&str> {
    let mut parts = room.split(':');
    (parts.next() == Some("discord")).then_some(())?;
    let guild = parts.next().filter(|guild| !guild.is_empty() && *guild != "@me")?;
    parts.next().filter(|channel| !channel.is_empty())?;
    Some(guild)
}

/// A bare guild from a server menu's target (`discord:<guild>` also read).
pub fn guild_of(target: &str) -> &str {
    kit::text::server_id(target.trim())
}

/// The next channel in `rooms` (what `rooms.list` answers) that belongs to `guild`, is not in
/// `tried`, and is not a voice channel, falling back to a voice one.
pub fn next_room(rooms: &[Value], guild: &str, tried: &[String]) -> Option<String> {
    let fresh = |room: &&Value| {
        room["server"] == guild && room["id"].as_str().is_some_and(|id| !tried.iter().any(|t| t == id))
    };
    let pick = rooms
        .iter()
        .filter(fresh)
        .find(|room| room["voice"] != true)
        .or_else(|| rooms.iter().find(fresh))?;
    pick["id"].as_str().map(str::to_owned)
}

/// What a refusal is said as.
pub fn failure(why: &str) -> String {
    format!("Couldn't make the invite: {why}")
}

impl InviteDefaults {
    /// The room an invite is made for: the channel itself, the open room when it is in
    /// that server, else the server's first channel in the sidebar.
    fn room_for(&mut self, kind: &str, target: &str, open: Option<&str>) -> Option<String> {
        if kind != "server" {
            return Some(target.trim().to_owned()).filter(|room| !room.is_empty());
        }
        let guild = guild_of(target);
        if let Some(room) = open.filter(|room| server_of_room(room) == Some(guild)) {
            return Some(room.to_owned());
        }
        self.listed_room(guild)
    }

    /// The next untried channel of `guild` the sidebar lists.
    fn listed_room(&mut self, guild: &str) -> Option<String> {
        match self.host.ask(yapfast_pdk::wire::method::ROOMS_LIST, json!({ "limit": 400 }), "rooms") {
            Some(HostReturn::Ok(Value::Array(rooms))) => next_room(&rooms, guild, &self.tried),
            _ => None,
        }
    }

    /// A refused server row: try the next channel (the host's own pick skips channels that deny
    /// invites, which a room list can't show), at most `TRIES` in all.
    fn retry(&mut self) -> bool {
        let Some(guild) = self.guild.clone().filter(|_| self.tried.len() < TRIES) else {
            return false;
        };
        let Some(room) = self.listed_room(&guild) else {
            return false;
        };
        self.send(&room);
        true
    }

    fn send(&mut self, room: &str) {
        self.tried.push(room.to_owned());
        let age = whole(&self.host.setting("invite_duration").unwrap_or_default());
        let uses = whole(&self.host.setting("max_uses").unwrap_or_default());
        let temporary = self.host.boolean("temporary_membership");
        if let Some(answer) = kit::server::create_invite(room, age, uses, temporary).ask(&mut self.host, "invite") {
            self.finished(&answer);
        }
    }

    fn quick(&mut self, kind: &str, target: &str, open: Option<&str>) {
        self.tried.clear();
        self.guild = (kind == "server").then(|| guild_of(target).to_owned());
        let Some(room) = self.room_for(kind, target, open) else {
            ui::toast_icon("Couldn't tell which channel to invite to.", "close");
            return;
        };
        self.send(&room);
    }

    fn finished(&mut self, answer: &HostReturn) {
        let Some(invite) = kit::server::new_invite_answer(answer) else {
            if self.retry() {
                return;
            }
            let why = kit::request::refusal(answer).unwrap_or_else(|| "Discord said no".to_owned());
            ui::toast_icon(&failure(&why), "close");
            return;
        };
        self.guild = None;
        let link = if invite.url.is_empty() { format!("https://discord.gg/{}", invite.code) } else { invite.url };
        let copied = self.host.boolean("copy_link") && yapfast_pdk::clipboard::write(&link).is_ok();
        if copied {
            if self.host.boolean("say_done") {
                ui::toast_icon(&format!("Invite link copied: {link}"), "copy");
            }
        } else if self.host.boolean("say_done") || self.host.boolean("copy_link") {
            // Nothing could be copied (the click was too long ago): the link is still said.
            ui::toast_icon(&format!("Invite made: {link}"), "link");
        }
    }
}

impl Plugin for InviteDefaults {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        for (tag, answer) in self.host.absorb(ctx).replies {
            if tag == "invite" {
                self.finished(&answer);
            }
        }
    }

    fn input(&mut self, ctx: &Context<'_>, input: Input) {
        if let Input::Menu { action, target } = input
            && action == "quick"
        {
            // A channel's own menu gives its room; a server's gives the guild.
            let kind = if server_of_room(&target).is_some() { "room" } else { "server" };
            self.quick(kind, &target, ctx.room());
        }
    }
}

yapfast_plugin!(InviteDefaults);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_parses() {
        let manifest: yapfast_pdk::json::Value = yapfast_pdk::json::from_str(MANIFEST).expect("the manifest is JSON");
        assert_eq!(manifest["menus"].as_array().map(Vec::len), Some(3));
    }

    #[test]
    fn selects_read_as_numbers() {
        assert_eq!(whole(&json!("604800")), 604800);
        assert_eq!(whole(&json!(5)), 5);
        assert_eq!(whole(&json!("x")), 0);
        assert_eq!(whole(&Value::Null), 0);
    }

    #[test]
    fn rooms_name_their_server() {
        assert_eq!(server_of_room("discord:41:7"), Some("41"));
        assert_eq!(server_of_room("discord:@me:7"), None);
        assert_eq!(server_of_room("41"), None);
        assert_eq!(server_of_room("discord:41"), None);
    }

    #[test]
    fn next_room_prefers_text_and_skips_tried() {
        let rooms = vec![
            json!({ "id": "discord:1:a", "server": "1", "voice": true }),
            json!({ "id": "discord:2:b", "server": "2" }),
            json!({ "id": "discord:1:c", "server": "1" }),
        ];
        let none: Vec<String> = Vec::new();
        assert_eq!(next_room(&rooms, "1", &none).as_deref(), Some("discord:1:c"));
        assert_eq!(next_room(&rooms[..1], "1", &none).as_deref(), Some("discord:1:a"));
        assert_eq!(next_room(&rooms, "9", &none), None);
        let tried = vec!["discord:1:c".to_owned()];
        assert_eq!(next_room(&rooms, "1", &tried).as_deref(), Some("discord:1:a"));
    }
}
