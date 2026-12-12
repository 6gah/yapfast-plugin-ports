//! What the logger keeps, where, and how it shows it: the person's choices,
//! kept in storage as one object and edited on the plugin's own page.

use serde::{Deserialize, Serialize};

/// One entry of a scope list: an id and the name it was picked by.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Named {
    pub id: String,
    pub name: String,
    /// A server's icon or a person's avatar, when Yapfast gave one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub icon: String,
}

/// Which messages are logged.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Scope {
    /// `true`: only what the lists name; `false`: everything but them.
    pub allow: bool,
    pub servers: Vec<Named>,
    /// Channels and threads, by their Yapfast room id.
    pub channels: Vec<Named>,
    /// DMs and group DMs, by their Yapfast room id.
    pub dms: Vec<Named>,
    pub people: Vec<Named>,
    /// In the allowlist mode, DMs are logged even when none is listed.
    pub always_dms: bool,
}

impl Default for Scope {
    fn default() -> Self {
        Scope { allow: false, servers: Vec::new(), channels: Vec::new(), dms: Vec::new(), people: Vec::new(), always_dms: true }
    }
}

impl Scope {
    /// Whether a message in `room` by `author` is logged.
    pub fn wanted(&self, room: &str, author: &str) -> bool {
        let (server, _) = kit::text::room_parts(room).unwrap_or(("", room));
        let dm = server == "@me";
        let has = |list: &[Named], id: &str| list.iter().any(|entry| entry.id == id);
        let listed = (!dm && has(&self.servers, server))
            || (!dm && has(&self.channels, room))
            || (dm && has(&self.dms, room))
            || has(&self.people, author);
        if self.allow {
            listed || (dm && self.always_dms && !has(&self.people, author) && self.dms.is_empty())
        } else {
            !listed
        }
    }

    pub fn list_mut(&mut self, which: &str) -> Option<&mut Vec<Named>> {
        Some(match which {
            "servers" => &mut self.servers,
            "channels" => &mut self.channels,
            "dms" => &mut self.dms,
            "people" => &mut self.people,
            _ => return None,
        })
    }

    pub fn list(&self, which: &str) -> &[Named] {
        match which {
            "servers" => &self.servers,
            "channels" => &self.channels,
            "dms" => &self.dms,
            _ => &self.people,
        }
    }
}

/// How a kept deleted message is drawn: Yapfast's `messages.retain_style`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeletedLook {
    pub red_text: bool,
    pub red_ground: bool,
    pub strike: bool,
    pub faded: bool,
    pub tag: bool,
}

impl Default for DeletedLook {
    fn default() -> Self {
        DeletedLook { red_text: true, red_ground: false, strike: false, faded: false, tag: false }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub deletes: bool,
    pub edits: bool,
    pub bots: bool,
    pub own: bool,
    /// Equicord's Ignore Self Edits.
    pub own_edits: bool,
    /// MessageLoggerEnhanced's Save Messages: off, nothing goes in the log.
    pub save: bool,
    /// Enhanced's Ignore Webhooks.
    pub webhooks: bool,
    /// Enhanced's Ignore Muted Guilds and Ignore Muted Channels.
    pub muted_servers: bool,
    pub muted_channels: bool,
    /// MessageLoggerV2's ignoreBlockedUsers.
    pub blocked: bool,
    /// Enhanced's Always Log Current Channel (the allowlist mode's).
    pub current: bool,
    /// Enhanced's Attachment File Extensions; empty keeps every kind.
    pub extensions: String,
    /// Enhanced's Clear Logs On Restart.
    pub clear_on_start: bool,
    /// MessageLoggerV2's toast for edits.
    pub toast_edits: bool,
    /// Enhanced's Show Where Message Is From, in the log window.
    pub where_from: bool,
    /// Enhanced's Messages To Display At Once In Logs.
    pub page_size: u32,
    /// Enhanced's Time Based Cleanup Minutes; 0 is off.
    pub minutes: u32,
    /// Enhanced's Preserve Current Channel: the open conversation's entries
    /// stay through the time-based cleanup.
    pub preserve_current: bool,
    /// Leave out age-restricted channels.
    pub nsfw: bool,
    pub ghost_pings: bool,
    pub toast_deletes: bool,
    pub collapse: bool,
    /// `inline`, `line`, `card` or `menu` (only the menu's Edit history).
    pub show_edits: String,
    pub max_edits: u32,
    pub look: DeletedLook,
    pub attachments: bool,
    /// Largest file kept, in KB.
    pub file_kb: u32,
    /// All kept files together, in KB.
    pub files_total_kb: u32,
    /// Enhanced's Message Limit; 0 is no limit (up to [`MOST_KEPT`]).
    pub keep: u32,
    /// The port's old Days Kept, read once into `minutes` (`Config::migrate`).
    #[serde(skip_serializing_if = "is_zero")]
    pub days: u32,
    /// `text` or `json`.
    pub export: String,
    pub newest_first: bool,
    pub scope: Scope,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            deletes: true,
            edits: true,
            bots: true,
            own: false,
            own_edits: false,
            save: true,
            webhooks: false,
            muted_servers: false,
            muted_channels: false,
            blocked: true,
            current: true,
            extensions: "png,jpg,jpeg,gif,webp,mp4,webm,mp3,ogg,wav".into(),
            clear_on_start: false,
            toast_edits: false,
            where_from: false,
            page_size: 100,
            minutes: 0,
            preserve_current: true,
            nsfw: false,
            ghost_pings: true,
            toast_deletes: false,
            collapse: false,
            show_edits: "inline".into(),
            max_edits: 5,
            look: DeletedLook::default(),
            attachments: true,
            file_kb: 512,
            files_total_kb: 8192,
            keep: 200,
            days: 0,
            export: "text".into(),
            newest_first: true,
            scope: Scope::default(),
        }
    }
}

/// The most log entries kept whatever the Message Limit says: the log is one
/// stored value, and a stored value has a size Yapfast holds.
pub const MOST_KEPT: u32 = 10000;

fn is_zero(n: &u32) -> bool {
    *n == 0
}

impl Config {
    /// Moves what an older version kept into what this one reads: Days Kept
    /// becomes Time Based Cleanup Minutes. Whether anything moved.
    pub fn migrate(&mut self) -> bool {
        if self.days > 0 {
            if self.minutes == 0 {
                self.minutes = self.days.saturating_mul(1440);
            }
            self.days = 0;
            return true;
        }
        false
    }

    /// How many entries the log keeps.
    pub fn most(&self) -> usize {
        (if self.keep == 0 { MOST_KEPT } else { self.keep.min(MOST_KEPT) }) as usize
    }

    /// Whether a file of this name is kept (Attachment File Extensions).
    pub fn keeps_file(&self, name: &str) -> bool {
        let wanted: Vec<String> = self.extensions.split(',').map(|ext| ext.trim().trim_start_matches('.').to_lowercase()).filter(|ext| !ext.is_empty()).collect();
        if wanted.is_empty() {
            return true;
        }
        let ext = name.rsplit_once('.').map(|(_, ext)| ext.to_lowercase()).unwrap_or_default();
        wanted.contains(&ext)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(id: &str) -> Named {
        Named { id: id.into(), name: id.into(), icon: String::new() }
    }

    #[test]
    fn old_days_become_minutes() {
        let mut config: Config = yapfast_pdk::json::from_str(r#"{"days": 2, "bots": false}"#).unwrap();
        assert!(!config.bots, "a saved choice stays");
        assert!(config.blocked && config.current, "a new one takes its default");
        assert!(config.migrate());
        assert_eq!((config.minutes, config.days), (2880, 0));
        assert!(!config.migrate());
    }

    #[test]
    fn limits_and_extensions() {
        let mut config = Config::default();
        assert_eq!(config.most(), 200);
        config.keep = 0;
        assert_eq!(config.most(), MOST_KEPT as usize);
        assert!(config.keeps_file("Cat.PNG") && !config.keeps_file("notes.txt") && !config.keeps_file("noext"));
        config.extensions = " ".into();
        assert!(config.keeps_file("notes.txt"));
    }

    #[test]
    fn blocklist_mode() {
        let mut scope = Scope::default();
        assert!(scope.wanted("discord:1:2", "9"));
        scope.servers.push(named("1"));
        assert!(!scope.wanted("discord:1:2", "9"), "a blocked server");
        assert!(scope.wanted("discord:3:4", "9"));
        scope.channels.push(named("discord:3:4"));
        assert!(!scope.wanted("discord:3:4", "9"), "a blocked channel");
        assert!(scope.wanted("discord:3:5", "9"));
        scope.dms.push(named("discord:@me:7"));
        assert!(!scope.wanted("discord:@me:7", "9"), "a blocked DM");
        assert!(scope.wanted("discord:@me:8", "9"));
        scope.people.push(named("42"));
        assert!(!scope.wanted("discord:5:6", "42"), "a blocked person anywhere");
        assert!(!scope.wanted("discord:@me:8", "42"));
    }

    #[test]
    fn allowlist_mode() {
        let mut scope = Scope { allow: true, always_dms: false, ..Scope::default() };
        assert!(!scope.wanted("discord:1:2", "9"), "nothing listed, nothing logged");
        scope.servers.push(named("1"));
        assert!(scope.wanted("discord:1:2", "9") && !scope.wanted("discord:3:4", "9"));
        scope.channels.push(named("discord:3:4"));
        assert!(scope.wanted("discord:3:4", "9") && !scope.wanted("discord:3:5", "9"));
        scope.people.push(named("42"));
        assert!(scope.wanted("discord:9:9", "42"), "a listed person anywhere");
        assert!(!scope.wanted("discord:@me:8", "9"));
        scope.dms.push(named("discord:@me:8"));
        assert!(scope.wanted("discord:@me:8", "9") && !scope.wanted("discord:@me:7", "9"));
        let open_dms = Scope { allow: true, always_dms: true, ..Scope::default() };
        assert!(open_dms.wanted("discord:@me:7", "9"), "DMs always, when asked");
        assert!(!open_dms.wanted("discord:1:2", "9"));
    }
}
