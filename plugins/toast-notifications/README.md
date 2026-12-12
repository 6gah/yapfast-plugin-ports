# Toast Notifications

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Show a pop-up toast in Yapfast for messages in your DMs, in channels you list, from friends in servers and that mention you: the server and channel over the message, and a click opens it. Yapfast already sends a desktop notification for DMs and mentions while you're away, so this adds only the in-app toast. A port of Equicord's ToastNotifications. Similar: Message Notifier, Ping Notifications.

**Port of** [ToastNotifications](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/toastNotifications) (Equicord, by Skully, Ethan, Buzzy, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Max Notifications | slider, default 3. Maximum number of notifications displayed at once. |
| Direct Messages | Switch, on by default. Show notifications for direct messages and group messages. |
| Mentions | Switch, on by default. Show notifications for messages that mention you in servers. |
| Friend Server Notifications | Switch, off by default. Show notifications when friends send messages in servers they share with you. |
| Ignore Users | string. Kept for older versions: moved once into Ignore Users on the plugin's page. |
| Notify For | string. A list of channel IDs (separate by commas) to always receive notifications from. |
| Also while Yapfast isn't in front | Switch, off by default. Yapfast's own desktop notification already covers DMs and mentions then; on, the toast shows as well. |

## Permissions

- `messages.read`: reads your messages
- `servers.read`: reads server details
- `people.read`: reads people's profiles
- `storage`: keeps its own data

## What differs from the original

- Friend server notifications start off, the owner's choice.
- Yapfast already sends a desktop notification for DMs and mentions while Yapfast isn't in front (Settings > Notifications, crates/yapfast-iced/src/settings/pages/notifications.rs; a click opens the conversation), so this port sends no system notification and shows its toast only while you're in Yapfast ('Also while Yapfast isn't in front' shows it then too). It adds only what Yapfast lacks: the in-app toast, channels you list and friends' messages in servers.
- Yapfast draws a plugin's toast bottom right and takes it away after a few seconds, so the original's position, timeout (with its progress bar and pause on hover) and opacity settings are not here. Several at once are flat rows with a divider between, in one toast.
- The message is a row (avatar, name, text) rather than Discord's own message, so no timestamp, name colour, embeds or pictures; a click opens the message rather than the channel, and right-click doesn't mark it read. A server's message has the original's header line (the server's icon, “Server › #channel”), all small bold on one line rather than the channel in the muted colour.
- Direct messages and group chats share one switch: Yapfast says a room is a DM, not which kind.
- Not here: a server's own notification level and mutes, and the do-not-disturb and streamer mode switches (a plugin can't read them). Added: Mentions in place of the notification level.
- Notify For is a list of channels picked by name (with the server's icon) from your sidebar, and Ignore Users a list of people picked by name with their avatars, not typed ids; ids typed into them before still count (Ignore Users' are moved into the list once).
- A message's @mentions, #channels and dates read as the real name, channel and day (a person is looked up with people.read when not seen yet); a role reads as @role. needs-host-API: a role's name in a message.
