# Split Large Messages

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Sends a message that is over Discord's length limit as several, split at lines, then words, keeping code blocks fenced in every part, paced so Discord's rate limit isn't hit. A port of Equicord's and BetterDiscord's SplitLargeMessages.

**Port of** [SplitLargeMessages](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/splitLargeMessages) (Equicord, by Reycko, justjxke, GPL-3.0-or-later); [SplitLargeMessages](https://betterdiscord.app/plugin/SplitLargeMessages) (BetterDiscord, by DevilBro, see the original). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Characters per message | integer, default 2000. 2000 for most accounts, 4000 with Nitro. |
| Split at | Newlines / Spaces / Strict character limit (default: Newlines). Prefer this boundary when splitting a message. |
| Leave gaps when splitting on an empty line | Switch, off by default. A part that starts or ends on an empty line keeps it (as ** **). |
| Close and reopen code blocks across parts | Switch, on by default |
| Number the parts (1/3) | Switch, off by default |
| Seconds between parts | slider, default 1. Minimum delay between each chunk. Discord takes five messages in five seconds. |
| Most parts | integer, default 0. 0 for no limit, as the original. |
| A message that needs more parts | Send it whole / Send the first parts (default: Send it whole). Sent whole, and Yapfast says it is too long; or the first parts are sent and the rest is dropped. |
| Send as a .txt file after this many characters | integer, default 0. 0 for never. A longer message goes as one message.txt file instead of parts. |

## Permissions

- `messages.intercept`: can change what you send
- `messages.send`: can send messages as you
- `messages.send.background`: sends messages automatically, without you doing anything. Automated sending can get your Discord account banned.
- `messages.attach`: sends files it makes with the messages it sends, as you

## What differs from the original

- Code blocks are closed at the end of a part and reopened, with their language, at the start of the next.
- Added: numbered parts and what happens to a message that needs more parts than the most.
- From BetterDiscord's SplitLargeMessages: Leave gaps, Most parts (0 for no limit) and sending a long message as a .txt file.
- No part counter on the message box: Yapfast gives plugins no place on it, so the original's red overflow counter and "3 Messages" tooltip aren't drawn.
- Not carried over: Equicord's splitting in slowmode and its slowmode maximum. Yapfast doesn't tell a plugin a channel's slowmode.
- Most parts defaults to 0 (no limit) like BetterDiscord's SplitLargeMessages.

## Notes

- The first part goes as your message; the rest are sent by the plugin, one per delay. After five seconds that is a send without a keystroke, which is why it asks for messages.send.background.
