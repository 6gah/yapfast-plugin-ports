# Auto Jump To Message

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

While you're in Yapfast, a message in another conversation that you'd be told about (a mention or a DM, or any message) puts up a toast that takes you there in one click, opening the conversation and showing the message. Leaves out muted servers and channels, and works everywhere except the servers and channels you pick or only in those. Yapfast already sends a desktop notification for DMs and mentions while you're away, so this adds only the in-app toast and jumping to the message. Yapfast doesn't let a plugin move the window by itself, so the jump waits for that click. A port of Equicord's AutoJumpToMessage.

**Port of** [AutoJumpToMessage](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/autoJumpToMessage) (Equicord, by k304, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Which messages | Mentions of you and DMs / Every message (default: Mentions of you and DMs) |
| Leave out muted servers and channels | Switch, on by default. As the original does. A channel muted through its category still counts. |
| Leave out bots and webhooks | Switch, off by default |
| Also while Yapfast isn't in front | Switch, off by default. Yapfast's own desktop notification already covers DMs and mentions then; on, the toast shows as well. |
| After an offer, that conversation waits | Not at all / 15 seconds / A minute / 5 minutes (default: 15 seconds). So a busy conversation doesn't stack offers. |
| Say what the message says | Switch, on by default. Off, the offer names only who wrote and where. |
| Show the message itself | Switch, on by default. After opening the conversation, scroll to the message. |

## Permissions

- `messages.read`: reads your messages
- `people.read`: reads people's profiles
- `servers.read`: reads server details
- `storage`: keeps its own data

## What differs from the original

- Yapfast already sends a desktop notification for DMs and mentions while Yapfast isn't in front (Settings > Notifications, crates/yapfast-iced/src/settings/pages/notifications.rs; a click opens the conversation, with 'Show what messages say' for its words), so this port doesn't send one and offers its toast only while Yapfast is in front ('Also while Yapfast isn't in front' offers it then too). It adds only what Yapfast lacks: an in-app toast while you're in Yapfast, jumping to the message itself, every-message mode, bot filtering and server/channel allow or block lists.
- Not automatic: the original switches to the channel by itself. Yapfast lets a plugin open a conversation (discord.open_room, messages.jump_to) only right after the person did something for that plugin, so it can't move the window while nobody is there. Each message puts up a toast naming its conversation instead, and one click on it opens the conversation and shows the message. The original's 'Only when unfocused' is turned round: that is the case Yapfast's own notification covers.
- The original acts on whatever Discord would notify about. Yapfast doesn't tell plugins its notification choices, so this offers mentions of you and DMs (or every message, if you choose), leaving out muted servers and channels as the original does; a channel muted only through its category isn't known to be muted.
- Added: every message instead of only notified ones, leaving out bots and webhooks, a conversation waiting a while after an offer, the message's words or not, scrolling to the message itself, and servers and channels picked from the sidebar as a blocklist or an allowlist.
- A message's @mentions, #channels and dates read as the real name, channel and day (a person is looked up with people.read when not seen yet); a role reads as @role, as the host gives no role names for a live message. needs-host-API: a role's name in a message.
