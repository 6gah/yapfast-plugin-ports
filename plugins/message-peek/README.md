# Message Peek

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Shows the last message of each direct message under its name in the DM list, as "Ann: see you at 8", with how long ago it was beside the name (5m, 3h, 2d). Gifs, voice messages, pictures, files and stickers read as what they are. Hide the preview for muted DMs. A port of Equicord's MessagePeek.

**Port of** [MessagePeek](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/equicordplugins/messagePeek) (Equicord, by prism, justjxke, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| What it shows | heading |
| The last message | Switch, on by default. Under the DM's name, in place of what the person is up to. |
| How long ago | Switch, on by default. After the name: 5m, 3h, 2d, 4mo, 1y. |
| Say You for your own messages | Switch, on by default |
| Hide for muted DMs and group chats | Switch, off by default. The preview and time of a muted conversation are left off. |
| Only for messages from the last | Any time / Hour / Day / Week / Month (default: Any time). An older message shows nothing, leaving what the person is up to there, as the original does after an hour with an activity. |
| Loading | heading |
| Look up the last message of the first 25 DMs at start | Switch, on by default. One message each, five at a time, three seconds apart, so Discord is not hammered. Off shows only messages that arrive while Yapfast runs. |

## Permissions

- `servers.read`: reads server details
- `messages.read`: reads your messages
- `channels.decorate`: marks, explains or hides rows in your channel list, the people in voice channels and the room in split view, and hears rows you drag beside the conversation
- `ui.modify`: can change Yapfast's interface

## What differs from the original

- The preview is the plugin's own words under the DM's name (ui.mark_row line), which replace what the person is up to there. The original shows an activity instead of the preview when the last message is over an hour old and the person has one; a plugin can't see a DM's activity, so the preview stays, and the Only for messages from the last choice (any time, hour, day, week, month) leaves older ones to Yapfast's own line. The original's activity icons (BetterActivities) are not drawn.
- The age (5m, 3h, 2d, 4mo, 1y) is a plain badge after the name, refreshed every minute; the original places it at the row's right edge. Group chats get both too. Yapfast has no icon for a GIF, a picture, a file or a sticker beside the preview, so each reads as words: sent a GIF, 2 images, voice message, the sticker's name.
- At start the last message of the first 25 DMs is asked, five at a time three seconds apart as the original does (one message each, from Discord when Yapfast hasn't loaded it), and kept in memory only: a message sent while Yapfast was closed shows after the next one or at the next start. A mention is read as the name the timeline shows. Added: your own messages as You (switch), the lookup switch, the age limit.
