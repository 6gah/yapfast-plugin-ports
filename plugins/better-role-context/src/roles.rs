//! A server's roles as `servers.details` gives them, and what is said of one.

use serde::{Deserialize, Serialize};
use yapfast_pdk::json::Value;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Role {
    pub id: String,
    pub name: String,
    pub colour: Option<u32>,
    /// The address of its icon on Discord's CDN.
    pub icon: Option<String>,
    pub position: i64,
    /// Discord's bit field, as a decimal string.
    pub permissions: String,
    pub mentionable: bool,
    pub managed: bool,
}

impl Role {
    /// The role every member has, whose id is the server's.
    pub fn everyone(server: &str) -> Role {
        Role { id: server.to_owned(), name: "@everyone".to_owned(), ..Role::default() }
    }

    pub fn bits(&self) -> u64 {
        self.permissions.trim().parse().unwrap_or(0)
    }
}

/// The bare Discord id in a Yapfast id, or the id as it is.
pub fn bare(id: &str) -> &str {
    kit::text::discord_id(id).unwrap_or(id)
}

/// The roles of a `servers.details` answer, highest first; any it can't read
/// are left out.
pub fn roles_of(details: &Value) -> Vec<Role> {
    let mut roles: Vec<Role> = details["roles"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|role| yapfast_pdk::json::from_value::<Role>(role.clone()).ok())
        .filter(|role| !role.id.is_empty())
        .collect();
    roles.sort_by(|a, b| b.position.cmp(&a.position));
    roles
}

/// `#rrggbb`.
pub fn hex(colour: u32) -> String {
    format!("#{:06x}", colour & 0xff_ffff)
}

/// Discord's permission bits, by name, as its role settings say them.
pub const PERMISSIONS: [(u8, &str); 49] = [
    (3, "Administrator"),
    (5, "Manage Server"),
    (28, "Manage Roles"),
    (4, "Manage Channels"),
    (1, "Kick Members"),
    (2, "Ban Members"),
    (40, "Timeout Members"),
    (13, "Manage Messages"),
    (27, "Manage Nicknames"),
    (29, "Manage Webhooks"),
    (30, "Manage Expressions"),
    (33, "Manage Events"),
    (34, "Manage Threads"),
    (7, "View Audit Log"),
    (19, "View Server Insights"),
    (41, "View Creator Monetization Analytics"),
    (17, "Mention @everyone, @here and All Roles"),
    (22, "Mute Members"),
    (23, "Deafen Members"),
    (24, "Move Members"),
    (8, "Priority Speaker"),
    (0, "Create Invite"),
    (26, "Change Nickname"),
    (10, "View Channels"),
    (11, "Send Messages"),
    (38, "Send Messages in Threads"),
    (35, "Create Public Threads"),
    (36, "Create Private Threads"),
    (12, "Send Text-to-Speech Messages"),
    (14, "Embed Links"),
    (15, "Attach Files"),
    (16, "Read Message History"),
    (6, "Add Reactions"),
    (18, "Use External Emoji"),
    (37, "Use External Stickers"),
    (43, "Create Expressions"),
    (44, "Create Events"),
    (31, "Use Application Commands"),
    (50, "Use External Apps"),
    (49, "Create Polls"),
    (46, "Send Voice Messages"),
    (39, "Use Activities"),
    (20, "Connect"),
    (21, "Speak"),
    (9, "Video"),
    (25, "Use Voice Activity"),
    (42, "Use Soundboard"),
    (45, "Use External Sounds"),
    (32, "Request to Speak"),
];

/// The names of the permissions a bit field grants, most powerful first.
pub fn permission_names(bits: u64) -> Vec<&'static str> {
    PERMISSIONS.iter().filter(|(bit, _)| bits & (1u64 << bit) != 0).map(|(_, name)| *name).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use yapfast_pdk::json::json;

    #[test]
    fn roles_read_highest_first() {
        let roles = roles_of(&json!({ "roles": [
            { "id": "2", "name": "Low", "position": 1, "permissions": "0", "mentionable": false, "managed": false },
            { "id": "3", "name": "High", "colour": 16711680, "position": 5, "permissions": "8", "mentionable": true, "managed": false },
            { "nonsense": true }
        ] }));
        assert_eq!(roles.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["High", "Low"]);
        assert_eq!(hex(roles[0].colour.unwrap()), "#ff0000");
        assert_eq!(permission_names(roles[0].bits()), ["Administrator"]);
        assert_eq!(bare("discord:123456789012345678"), "123456789012345678");
    }
}
