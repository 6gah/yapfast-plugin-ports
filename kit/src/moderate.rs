//! Moderating a member as the account does from their menu: `discord.moderate`
//! (`servers.manage`, answered later, Discord's own permissions decide and a
//! refusal is Discord's sentence), and the `permission` a menu row's `when`
//! may name so a Kick row shows only to someone who may kick.
//!
//! ```ignore
//! kit::moderate::timeout(server, person, 10).reason("spam").request().ask(&mut host, "mod");
//! kit::moderate::ban(server, person).delete_seconds(86_400).request().ask(&mut host, "ban");
//! // manifest: "when": { "permission": "kick_members" }  -> kit::moderate::is_permission("kick_members")
//! ```
//!
//! The builder clamps to Yapfast's ranges: a timeout of 1 to 40,320 minutes,
//! a ban's message deletion up to 604,800 seconds.

use yapfast_pdk::json::{Value, json};
use yapfast_pdk::wire::method;

use crate::request::Request;

/// Discord permission names a menu row's `when.permission` takes.
pub const PERMISSIONS: [&str; 21] = [
    "create_instant_invite",
    "kick_members",
    "ban_members",
    "moderate_members",
    "manage_roles",
    "manage_channels",
    "manage_guild",
    "change_nickname",
    "manage_nicknames",
    "view_channel",
    "send_messages",
    "read_message_history",
    "manage_messages",
    "manage_threads",
    "connect",
    "mute_members",
    "deafen_members",
    "move_members",
    "view_audit_log",
    "manage_guild_expressions",
    "create_events",
];

/// Whether a word is a permission `when.permission` takes (`administrator` too).
pub fn is_permission(word: &str) -> bool {
    word == "administrator" || PERMISSIONS.contains(&word)
}

/// The permission a kind of action needs, for a menu row's `when`.
pub fn permission_for(action: &str) -> Option<&'static str> {
    Some(match action {
        "timeout" | "end_timeout" => "moderate_members",
        "kick" => "kick_members",
        "ban" | "unban" => "ban_members",
        "add_role" | "remove_role" => "manage_roles",
        "mute" | "unmute" => "mute_members",
        "deafen" | "undeafen" => "deafen_members",
        "move" | "disconnect" => "move_members",
        _ => return None,
    })
}

/// One moderation, built.
#[derive(Clone, Debug, PartialEq)]
pub struct Moderate {
    server: String,
    person: String,
    action: &'static str,
    minutes: Option<u32>,
    delete_seconds: Option<u32>,
    role: Option<String>,
    channel: Option<String>,
    reason: Option<String>,
}

impl Moderate {
    pub const MAX_MINUTES: u32 = 40_320;
    pub const MAX_DELETE_SECONDS: u32 = 604_800;

    fn new(server: &str, person: &str, action: &'static str) -> Self {
        Moderate {
            server: yapfast_pdk::discord::server_id(server).to_owned(),
            person: yapfast_pdk::discord::person_id(person).to_owned(),
            action,
            minutes: None,
            delete_seconds: None,
            role: None,
            channel: None,
            reason: None,
        }
    }

    /// Why, for the audit log.
    pub fn reason(mut self, reason: &str) -> Self {
        let reason = crate::ui::clip(reason.trim(), 512);
        self.reason = (!reason.is_empty()).then_some(reason);
        self
    }

    /// A ban's message deletion, clamped to a week.
    pub fn delete_seconds(mut self, seconds: u32) -> Self {
        if self.action == "ban" {
            self.delete_seconds = Some(seconds.min(Self::MAX_DELETE_SECONDS));
        }
        self
    }

    pub fn action(&self) -> &'static str {
        self.action
    }

    /// `discord.moderate`, to make with [`Request::ask`].
    pub fn request(&self) -> Request {
        let mut payload = json!({ "server": self.server, "person": self.person, "action": self.action });
        let map = payload.as_object_mut().expect("an object");
        let mut put = |key: &str, value: Value| {
            map.insert(key.to_owned(), value);
        };
        if let Some(m) = self.minutes {
            put("minutes", m.into());
        }
        if let Some(s) = self.delete_seconds {
            put("delete_seconds", s.into());
        }
        if let Some(r) = &self.role {
            put("role", r.as_str().into());
        }
        if let Some(c) = &self.channel {
            put("channel", c.as_str().into());
        }
        if let Some(r) = &self.reason {
            put("reason", r.as_str().into());
        }
        Request::new(method::DISCORD_MODERATE, payload)
    }
}

/// Times out for `minutes` (clamped to 1..=40,320).
pub fn timeout(server: &str, person: &str, minutes: u32) -> Moderate {
    let mut m = Moderate::new(server, person, "timeout");
    m.minutes = Some(minutes.clamp(1, Moderate::MAX_MINUTES));
    m
}

pub fn end_timeout(server: &str, person: &str) -> Moderate {
    Moderate::new(server, person, "end_timeout")
}

pub fn kick(server: &str, person: &str) -> Moderate {
    Moderate::new(server, person, "kick")
}

pub fn ban(server: &str, person: &str) -> Moderate {
    Moderate::new(server, person, "ban")
}

pub fn unban(server: &str, person: &str) -> Moderate {
    Moderate::new(server, person, "unban")
}

/// `add_role` / `remove_role` for a role's bare id.
pub fn role(server: &str, person: &str, role: &str, add: bool) -> Moderate {
    let mut m = Moderate::new(server, person, if add { "add_role" } else { "remove_role" });
    m.role = Some(role.trim().to_owned());
    m
}

/// `mute` / `unmute` in voice.
pub fn mute(server: &str, person: &str, on: bool) -> Moderate {
    Moderate::new(server, person, if on { "mute" } else { "unmute" })
}

/// `deafen` / `undeafen` in voice.
pub fn deafen(server: &str, person: &str, on: bool) -> Moderate {
    Moderate::new(server, person, if on { "deafen" } else { "undeafen" })
}

/// `move` to a voice channel (its bare id).
pub fn move_to(server: &str, person: &str, channel: &str) -> Moderate {
    let mut m = Moderate::new(server, person, "move");
    m.channel = Some(channel.trim().to_owned());
    m
}

pub fn disconnect(server: &str, person: &str) -> Moderate {
    Moderate::new(server, person, "disconnect")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timeouts_and_bans_clamp() {
        let t = timeout("discord:1", "<@42>", 99_999).reason(" spam ").request();
        assert_eq!(t.method, "discord.moderate");
        assert_eq!(t.payload, json!({ "server": "1", "person": "42", "action": "timeout", "minutes": 40_320, "reason": "spam" }));
        assert_eq!(timeout("1", "2", 0).request().payload["minutes"], 1);
        let b = ban("1", "2").delete_seconds(9_999_999).request().payload;
        assert_eq!(b["delete_seconds"], 604_800);
        assert_eq!(kick("1", "2").delete_seconds(5).request().payload.get("delete_seconds"), None);
    }

    #[test]
    fn the_other_actions() {
        assert_eq!(role("1", "2", "9", true).request().payload["role"], "9");
        assert_eq!(role("1", "2", "9", false).action(), "remove_role");
        assert_eq!(mute("1", "2", false).action(), "unmute");
        assert_eq!(deafen("1", "2", true).action(), "deafen");
        assert_eq!(move_to("1", "2", "7").request().payload["channel"], "7");
        assert_eq!(disconnect("1", "2").action(), "disconnect");
        assert_eq!(end_timeout("1", "2").action(), "end_timeout");
        assert_eq!(unban("1", "2").action(), "unban");
    }

    #[test]
    fn permissions_for_menu_rows() {
        assert!(is_permission("kick_members") && is_permission("administrator") && !is_permission("kick"));
        assert_eq!(permission_for("kick"), Some("kick_members"));
        assert_eq!(permission_for("timeout"), Some("moderate_members"));
        assert_eq!(permission_for("nope"), None);
        for action in ["timeout", "end_timeout", "kick", "ban", "unban", "add_role", "remove_role", "mute", "unmute", "deafen", "undeafen", "move", "disconnect"] {
            assert!(is_permission(permission_for(action).unwrap()), "{action}");
        }
    }
}
