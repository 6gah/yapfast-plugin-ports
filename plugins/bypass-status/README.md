# Bypass Status

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Lets chosen people, servers, channels and group chats still notify you while your status is Do Not Disturb: pick them by name or from their right-click menu, choose whether a server needs a mention to get through, and whether the people you pick also break through in servers. A port of Equicord's BypassStatus and BetterDiscord's PriorityDM.

**Port of** [BypassStatus](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/equicordplugins/bypassStatus) (Equicord, by Inbestigator, GPL-3.0-or-later); [PriorityDM](https://github.com/Snusene/BetterDiscordPlugins/blob/a60205b18f394a2a2bf664194ab251532369dfc3/PriorityDM/PriorityDM.plugin.js) (BetterDiscord, by Snues, see the original). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Status to use | Do Not Disturb / Idle / Invisible / Online (default: Do Not Disturb). The status the account has while the listed people and places break through. Do Not Disturb is what Yapfast holds notifications back in; the others show them the way you listed. |
| What gets through from servers and channels | Only when they mention me / Every notification (default: Only when they mention me). A listed server or channel breaks through Do Not Disturb for mentions of you only, or for every message Yapfast would have notified you about. Listed group chats always let every message through. |
| People break through in servers too | Switch, off by default. Off: a listed person only breaks through in DMs. On: their mentions of you in servers do as well. |
| Respect silent pings | Switch, on by default. A message sent @silent does not break through. |
| Play the notification sound | Switch, on by default. Off shows the notification without Yapfast's message sound. |

## Permissions

- `notifications.intercept`: sees your notifications about messages and can change them, add buttons to them, keep them back or show them through Do Not Disturb
- `storage`: keeps its own data
- `servers.read`: reads server details
- `people.read`: reads people's profiles

## What differs from the original

- Checked against Yapfast's own features (Settings > Notifications, per-server and per-channel levels, the status menu): nothing lets a message notify while the status is Do Not Disturb (docs/discord/messages.md says nothing notifies then), so the whole plugin is ported.
- Equicord's three comma-separated id boxes and PriorityDM's menu toggles are lists picked by name and icon on the settings page (people, servers, channels and group chats), or added and removed from the right-click menu of a person, server, channel or group chat (Bypass Do Not Disturb), with no typed ids.
- A listed person's DMs show through Do Not Disturb, and 'People break through in servers too' (Equicord's allow-outside-of-DMs) adds their mentions of you in servers. A listed server or channel lets mentions through (Equicord) or, with 'What gets through from servers and channels', every notification Yapfast would have made. A listed group chat lets every message through (PriorityDM).
- The notification is Yapfast's own: its usual pop-up, text and message sound, shown through Do Not Disturb with notification_pre_show. The original draws its own notification and navigates on click; Yapfast's opens the conversation.
- Only notifications Yapfast would have made are asked: a muted channel or one whose level is Nothing stays quiet, which is stricter than the originals.
- Equicord's 'Status to use' is a setting here (Do Not Disturb, Idle, Invisible, Online; Do Not Disturb to start with), and 'Play the notification sound' and 'Respect silent pings' are there too. PriorityDM's 'Override Streamer Mode' has no setting: Yapfast has no streamer mode a plugin can read (needs-host-API: streamer mode state).
- PriorityDM's one-notification-per-second limit is not kept: Yapfast shows what Discord sends.
- Equicord's imported id lists (guilds, channels, users) can't be carried over: they were typed ids, and these lists hold names. Add them again from the page or a menu.
