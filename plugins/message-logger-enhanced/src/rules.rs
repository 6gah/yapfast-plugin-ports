//! Which messages are logged: MessageLoggerEnhanced's `shouldIgnore`, in its
//! order. User beats channel beats server, and a whitelist keeps while a
//! higher blacklist still ignores.

use std::collections::HashSet;

/// The ids one list holds, by kind.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ids {
    pub servers: Vec<String>,
    pub channels: Vec<String>,
    pub people: Vec<String>,
}

/// The settings that decide it.
#[derive(Clone, Debug, Default)]
pub struct Rules {
    pub log_deletes: bool,
    pub log_edits: bool,
    pub ignore_bots: bool,
    pub ignore_webhooks: bool,
    pub ignore_self: bool,
    pub ignore_self_edits: bool,
    pub ignore_muted_servers: bool,
    pub ignore_muted_channels: bool,
    pub always_dms: bool,
    pub always_current: bool,
    pub cache_from_servers: bool,
    pub white: Ids,
    pub black: Ids,
}

/// What Yapfast says is true now.
#[derive(Clone, Copy, Debug, Default)]
pub struct World<'a> {
    /// The conversation on screen.
    pub current: Option<&'a str>,
}

/// Muted servers and channels, as `servers.list` last said.
#[derive(Clone, Debug, Default)]
pub struct Muted {
    pub servers: HashSet<String>,
    pub channels: HashSet<String>,
}

/// One message, for the rules.
#[derive(Clone, Copy, Debug, Default)]
pub struct Subject<'a> {
    pub room: &'a str,
    pub author: &'a str,
    pub own: bool,
    pub bot: bool,
    pub webhook: bool,
    pub ghost: bool,
    /// Known only from what the logger saw arrive, not from what Yapfast had
    /// loaded when it went (Enhanced's `isCachedByUs`).
    pub from_cache: bool,
    /// An edit rather than a deletion.
    pub edit: bool,
}

fn has(list: &[String], id: &str) -> bool {
    !id.is_empty() && list.iter().any(|item| item == id)
}

/// Whether the message is left out of the log.
pub fn should_ignore(rules: &Rules, world: &World<'_>, muted: &Muted, subject: &Subject<'_>) -> bool {
    if if subject.edit { !rules.log_edits } else { !rules.log_deletes } {
        return true;
    }
    let (server, channel) = kit::text::room_parts(subject.room).unwrap_or(("", subject.room));
    let server = if server == "@me" { "" } else { server };
    let dm = kit::text::is_dm(subject.room);
    let is_current = world.current == Some(subject.room);

    if rules.ignore_self && subject.own {
        return true;
    }
    if subject.own && subject.edit && rules.ignore_self_edits {
        return true;
    }
    if rules.always_dms && dm {
        return false;
    }
    let log_current = rules.always_current && is_current;

    let author_white = has(&rules.white.people, subject.author);
    let channel_white = has(&rules.white.channels, subject.room);
    let server_white = has(&rules.white.servers, server);
    let author_black = has(&rules.black.people, subject.author);
    let channel_black = has(&rules.black.channels, subject.room);
    let server_black = has(&rules.black.servers, server);
    let any_white = author_white || channel_white || server_white;
    let any_black = author_black || channel_black || server_black;

    if rules.ignore_bots && subject.bot && !author_white {
        return true;
    }
    if rules.ignore_webhooks && subject.webhook && !author_white {
        return true;
    }
    if subject.ghost {
        return false;
    }
    if author_white {
        return false;
    }
    if author_black {
        return true;
    }
    if channel_white {
        return false;
    }
    if channel_black {
        return true;
    }
    if log_current {
        return false;
    }
    if any_white {
        return false;
    }
    if subject.from_cache && !rules.cache_from_servers && !server.is_empty() && !server_white {
        return true;
    }
    if any_black && (!author_white || !channel_white) {
        return true;
    }
    if rules.ignore_muted_servers && !server.is_empty() && muted.servers.contains(server) {
        return true;
    }
    if rules.ignore_muted_channels && !server.is_empty() && muted.channels.contains(channel) {
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(servers: &[&str], channels: &[&str], people: &[&str]) -> Ids {
        let own = |items: &[&str]| items.iter().map(|item| item.to_string()).collect();
        Ids { servers: own(servers), channels: own(channels), people: own(people) }
    }

    fn rules() -> Rules {
        Rules { log_deletes: true, log_edits: true, always_dms: true, always_current: true, ..Rules::default() }
    }

    fn subject<'a>(room: &'a str, author: &'a str) -> Subject<'a> {
        Subject { room, author, ..Subject::default() }
    }

    fn ignored(rules: &Rules, muted: &Muted, subject: Subject<'_>) -> bool {
        should_ignore(rules, &World::default(), muted, &subject)
    }

    #[test]
    fn nothing_is_ignored_by_default() {
        assert!(!ignored(&rules(), &Muted::default(), subject("discord:1:2", "9")));
        assert!(!ignored(&rules(), &Muted::default(), subject("discord:@me:2", "9")));
    }

    #[test]
    fn the_log_switches_come_first() {
        let off = Rules { log_deletes: false, ..rules() };
        assert!(ignored(&off, &Muted::default(), subject("discord:1:2", "9")));
        assert!(!ignored(&off, &Muted::default(), Subject { edit: true, ..subject("discord:1:2", "9") }));
        let no_edits = Rules { log_edits: false, ..rules() };
        assert!(ignored(&no_edits, &Muted::default(), Subject { edit: true, ..subject("discord:1:2", "9") }));
    }

    #[test]
    fn user_beats_channel_beats_server() {
        let muted = Muted::default();
        let blocked_server = Rules { black: ids(&["1"], &[], &[]), ..rules() };
        assert!(ignored(&blocked_server, &muted, subject("discord:1:2", "9")));
        // A whitelisted channel in a blacklisted server is kept.
        let kept_channel = Rules { black: ids(&["1"], &[], &[]), white: ids(&[], &["discord:1:2"], &[]), ..rules() };
        assert!(!ignored(&kept_channel, &muted, subject("discord:1:2", "9")));
        assert!(ignored(&kept_channel, &muted, subject("discord:1:3", "9")));
        // A blacklisted channel in a whitelisted server is ignored.
        let lost_channel = Rules { white: ids(&["1"], &[], &[]), black: ids(&[], &["discord:1:2"], &[]), ..rules() };
        assert!(ignored(&lost_channel, &muted, subject("discord:1:2", "9")));
        assert!(!ignored(&lost_channel, &muted, subject("discord:1:3", "9")));
        // A blacklisted user in a whitelisted channel is ignored; a whitelisted user in a blacklisted channel is kept.
        let user_over_channel = Rules { white: ids(&[], &["discord:1:2"], &[]), black: ids(&[], &[], &["9"]), ..rules() };
        assert!(ignored(&user_over_channel, &muted, subject("discord:1:2", "9")));
        assert!(!ignored(&user_over_channel, &muted, subject("discord:1:2", "8")));
        let user_kept = Rules { white: ids(&[], &[], &["9"]), black: ids(&[], &["discord:1:2"], &[]), ..rules() };
        assert!(!ignored(&user_kept, &muted, subject("discord:1:2", "9")));
        assert!(ignored(&user_kept, &muted, subject("discord:1:2", "8")));
    }

    #[test]
    fn bots_webhooks_and_yourself() {
        let muted = Muted::default();
        let strict = Rules { ignore_bots: true, ignore_webhooks: true, ignore_self: true, ignore_self_edits: true, ..rules() };
        assert!(ignored(&strict, &muted, Subject { bot: true, ..subject("discord:1:2", "9") }));
        assert!(ignored(&strict, &muted, Subject { webhook: true, ..subject("discord:1:2", "9") }));
        assert!(ignored(&strict, &muted, Subject { own: true, ..subject("discord:@me:2", "9") }), "yourself, even in a DM");
        // A whitelisted bot is kept; a ghost ping from a bot is still a bot.
        let bot_ok = Rules { white: ids(&[], &[], &["9"]), ..strict.clone() };
        assert!(!ignored(&bot_ok, &muted, Subject { bot: true, ..subject("discord:1:2", "9") }));
        assert!(ignored(&strict, &muted, Subject { bot: true, ghost: true, ..subject("discord:1:2", "9") }));
        // Only your edits.
        let edits_only = Rules { ignore_self_edits: true, ..rules() };
        assert!(ignored(&edits_only, &muted, Subject { own: true, edit: true, ..subject("discord:1:2", "9") }));
        assert!(!ignored(&edits_only, &muted, Subject { own: true, ..subject("discord:1:2", "9") }));
    }

    #[test]
    fn dms_and_the_open_channel_are_kept_as_asked() {
        let muted = Muted::default();
        let blocked_everywhere = Rules { black: ids(&["1"], &["discord:@me:2"], &["9"]), ..rules() };
        // Always Log Direct Messages comes before the blacklist, as Enhanced's does.
        assert!(!ignored(&blocked_everywhere, &muted, subject("discord:@me:2", "9")));
        let no_dm_rule = Rules { always_dms: false, ..blocked_everywhere.clone() };
        assert!(ignored(&no_dm_rule, &muted, subject("discord:@me:2", "8")));
        // The open channel is kept though its server is blacklisted, but not a blacklisted user's.
        let world = World { current: Some("discord:1:2") };
        let server_black = Rules { black: ids(&["1"], &[], &[]), ..rules() };
        assert!(!should_ignore(&server_black, &world, &muted, &subject("discord:1:2", "9")));
        assert!(should_ignore(&server_black, &world, &muted, &subject("discord:1:3", "9")));
        let user_black = Rules { black: ids(&[], &[], &["9"]), ..rules() };
        assert!(should_ignore(&user_black, &world, &muted, &subject("discord:1:2", "9")));
        let not_current = Rules { always_current: false, ..server_black };
        assert!(should_ignore(&not_current, &world, &muted, &subject("discord:1:2", "9")));
    }

    #[test]
    fn a_ghost_ping_is_kept_past_the_lists_but_not_a_blocked_user() {
        let muted = Muted::default();
        let lists = Rules { black: ids(&["1"], &["discord:1:2"], &[]), ..rules() };
        assert!(!ignored(&lists, &muted, Subject { ghost: true, ..subject("discord:1:2", "9") }));
        let user = Rules { black: ids(&[], &[], &["9"]), ..rules() };
        assert!(!ignored(&user, &muted, Subject { ghost: true, ..subject("discord:1:2", "9") }), "Enhanced keeps ghost pings before it asks about the user");
    }

    #[test]
    fn what_is_only_cached_stays_out_of_servers() {
        let muted = Muted::default();
        let cached = Subject { from_cache: true, ..subject("discord:1:2", "9") };
        assert!(ignored(&rules(), &muted, cached), "Cache Messages From Servers is off");
        assert!(!ignored(&Rules { cache_from_servers: true, ..rules() }, &muted, cached));
        assert!(!ignored(&Rules { white: ids(&["1"], &[], &[]), ..rules() }, &muted, cached), "a whitelisted server");
        assert!(!ignored(&rules(), &muted, Subject { from_cache: true, ..subject("discord:@me:2", "9") }), "a DM");
    }

    #[test]
    fn muted_servers_and_channels() {
        let muted = Muted { servers: HashSet::from(["1".to_owned()]), channels: HashSet::from(["5".to_owned()]) };
        let rules = Rules { ignore_muted_servers: true, ignore_muted_channels: true, ..rules() };
        assert!(ignored(&rules, &muted, subject("discord:1:2", "9")));
        assert!(ignored(&rules, &muted, subject("discord:3:5", "9")));
        assert!(!ignored(&rules, &muted, subject("discord:3:6", "9")));
        let kept = Rules { white: ids(&[], &["discord:1:2"], &[]), ..rules.clone() };
        assert!(!ignored(&kept, &muted, subject("discord:1:2", "9")), "a whitelisted channel in a muted server");
        assert!(!ignored(&Rules { ignore_muted_servers: false, ..rules }, &muted, subject("discord:1:2", "9")));
    }
}
