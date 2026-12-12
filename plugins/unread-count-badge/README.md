# Unread Count Badge

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Shows how many unread messages a channel or DM has as a number after its name in the sidebar. Counts the messages that arrive while Yapfast runs; a conversation that was already unread says 1+. Choose whether muted channels count, cap it at 99+, and whether DMs get one. A port of Equicord's UnreadCountBadge.

**Port of** [UnreadCountBadge](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/equicordplugins/unreadBadgeCount) (Equicord, by Joona, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Where | heading |
| Show on muted channels | Switch, off by default. Count unread messages in channels and DMs you muted too. |
| Direct messages too | Switch, on by default. Show the count after a DM's name on the DM home. The original is for channels only. |
| The number | heading |
| Show 99+ instead of the real amount | Switch, off by default. The original calls this +99. |
| Colour | Accent / Green / Yellow / Plain (default: Accent) |
| Face | Solid / Tinted / Plain (default: Solid) |

## Permissions

- `servers.read`: reads server details
- `messages.read`: reads your messages
- `channels.decorate`: marks, explains or hides rows in your channel list, the people in voice channels and the room in split view, and hears rows you drag beside the conversation

## What differs from the original

- Discord tells Yapfast whether a room is unread, not how many messages (its unread count is a 1 for any), so the number is counted by the plugin from the messages that arrive while Yapfast runs and shown on the row; a room that was already unread when Yapfast started says 1+ until you open it. Opening a room, or reading it elsewhere, clears the count. Messages sent while Yapfast was closed are not counted.
- The original draws Discord's own number badge beside the channel name; here it is a badge on the row (Yapfast's member-badge face, Solid, Tinted or Plain, in a tone you pick), drawn after the name like the other row badges. Threads' spine badges and the mention dot on the channel icon are not there: a row has no thread slot.
- The sidebar's rooms are read on start, on every settings change and when a room opens; Yapfast's own unread pill and mention count stay as they are. Added: 99+ (the original's +99), a DM switch (the original is for channels only), the colour and face of the badge.
