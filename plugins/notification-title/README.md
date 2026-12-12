# Notification Title

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Makes desktop notifications more informative: the title says who wrote, who they replied to and where (channel and server), as the original puts it, or on one line. Choose which parts to show and where it works. A port of Equicord's NotificationTitle.

**Port of** [NotificationTitle](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/equicordplugins/notificationTitle.discordDesktop) (Equicord, by Kyuuhachi, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Title layout | Name, then place below / Name and the place on one line (default: Name, then place below). Two lines puts the place under the name, as the original does. One line keeps the title short for notifications that cut off. |
| Say where it was sent | Switch, on by default. The channel in a server, and the server's name. Direct messages have no place. |
| Include the server's name | Switch, on by default. Off shows only the channel. |
| Say who a reply answers | Switch, on by default. A reply's title reads "Ann replied to Bob" instead of only the author. Only for the conversation that is open; a notification from another one keeps just the author. |

## Permissions

- `notifications.intercept`: sees your notifications about messages and can change them, add buttons to them, keep them back or show them through Do Not Disturb
- `servers.read`: reads server details
- `storage`: keeps its own data

## What differs from the original

- Checked against Yapfast's own features (Settings > Notifications: desktop notifications on or off and what they show; per-server and per-channel levels): its notification title already reads 'Name in #channel (Server)' and nothing lets you change its layout or add who a reply answers, so the plugin is ported whole.
- Equicord rewrites the title from Discord's own channel, guild and user stores. Yapfast gives the plugin the title it would show, 'Name in #channel (Server)', and the plugin takes that apart and puts it together again; a title in any other shape is left as Yapfast made it.
- The reply's other author is the one Yapfast puts in the notification (reply_author_name), in every conversation, whether it is open or not. It is the name where the message was sent, so a server nickname when there is one. A reply whose original Discord didn't send shows only the author. The words are 'Name replied to Other'; Discord's own translated label (CHANNEL_MESSAGE_REPLY_A11Y_LABEL) isn't available to plugins.
- Threads and forum posts: Yapfast's title doesn't say a thread's parent channel, so it reads as Yapfast names the place, not Equicord's 'thread in #parent'. Group DMs show the group's name as Yapfast gives it.
- Added: one-line layout, leaving out the place or only the server name, leaving out the reply, and servers, channels and DMs to include or leave out. The original has no settings.
- Only message notifications are asked (friend requests and calls are not); a notification held back (Do Not Disturb, muted) stays held back, with the new title, and one another plugin showed through Do Not Disturb stays shown. The body is not changed.
