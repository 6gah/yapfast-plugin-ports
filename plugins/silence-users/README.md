# Silence Users

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Silences the pop-ups and sounds of chosen people's messages without blocking them: pick the people by name or from their menu, whether it is every notification or only their mentions of you, whether DMs count too, and which servers, channels and DMs it covers. A port of Equicord's SilenceUsers.

**Port of** [SilenceUsers](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/equicordplugins/silenceUsers) (Equicord, by dka, GPL-3.0-or-later); [NotificationWhitelist](https://github.com/deathbyprograms/BetterDiscordAddons/blob/41e0911b8c317c589abc702b34d9d5b4af8a0b22/dist/NotificationWhitelist/NotificationWhitelist.plugin.js) (BetterDiscord, by DeathByPrograms, see the original). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| What to silence | Every notification from them / Only when they mention me (default: Every notification from them). Every notification from them, or only the ones where they mention you (a @mention, a reply to you, @everyone). Yapfast tells you about DMs and mentions, so in a server the two are the same unless a channel notifies for every message. |
| Silence their DMs too | Switch, on by default. Off leaves direct and group messages from them as they are. |

## Permissions

- `notifications.intercept`: sees your notifications about messages and can change them, add buttons to them, keep them back or show them through Do Not Disturb
- `storage`: keeps its own data
- `servers.read`: reads server details
- `people.read`: reads people's profiles

## What differs from the original

- Checked against Yapfast's own features (Settings > Notifications: desktop notifications on or off and what they show; per-server and per-channel notification levels and mutes; a person's menu: Ignore, Block): none of them keeps one person's notifications back while their messages stay visible (Ignore hides the messages), so the whole plugin is ported.
- Equicord's plugin does two things: it drops the notification of a message from a listed id, and it strips the mentions from the message so the server badge doesn't count them. Yapfast keeps the first: a silenced person's notification makes no pop-up and no message sound (notification_pre_show). The second can't be done: unread and mention counts are Discord's own and a plugin can't change them (needs-host-API: a read-state or mention-count hook).
- Equicord's comma-separated id box is a list of people picked by name with their avatars, or added and removed from a person's menu (Silence or unsilence this person), with no typed ids.
- Added: 'What to silence' (every notification, or only when they mention you), 'Silence their DMs too' (Equicord's text says DMs are untouched, its code silences them: the setting takes either), and where it works as servers, channels and DMs to include or leave out, the BetterDiscord NotificationWhitelist's idea of scope applied to people. NotificationWhitelist's own whitelist/blacklist of servers, folders and channels, with no people, is not ported separately: Yapfast has per-server and per-channel notification levels.
- Only message notifications are asked (friend requests and calls are not), and a notification Yapfast was not going to show (Do Not Disturb, muted) is left as it was.
