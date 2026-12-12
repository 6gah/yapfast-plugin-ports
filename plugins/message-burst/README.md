# Message Burst

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Sends a quick follow-up as an edit of your last message, when nobody has spoken in between. Heads up: it edits your messages without a click, so it asks to send on its own, and readers see the message grow. A port of Equicord's MessageBurst.

**Port of** [MessageBurst](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/messageBurst) (Equicord, by port22exposed, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| The duration of bursts, in seconds | integer, default 3. A message sent within this long of your last one is added to it. |
| Join with | A new line / A space / A blank line (default: A new line). What goes between your last message and the one added to it. |
| Merge replies too | Switch, off by default. A reply is merged into your last message, and loses its reply. |
| In DMs | Switch, on by default |
| In servers | Switch, on by default |
| Merge when the last message has an attachment | Switch, off by default. Also add to your last message when it carries a file. |
| Say when a message was merged | Switch, off by default |

## Permissions

- `messages.intercept`: can change what you send
- `messages.read`: reads your messages
- `messages.send`: can send messages as you
- `messages.send.background`: sends messages automatically, without you doing anything. Automated sending can get your Discord account banned.
- `servers.read`: reads server details

## What differs from the original

- Yapfast shows the person a short line ("Added to your last message") when it blocks the send, because a hook can block a send but not hide that it did.
- Added: how to join, merging replies, DMs and servers separately. The time window (3 seconds by default, as in the original) and merging into a message with a file are settings, as there.
- If the edit is refused, the message is sent on its own instead of being lost.
- Join with takes the place of Equicord's Use space (a space instead of a new line), and also offers a blank line.

## Notes

- The edit is made for you, not on a click of yours, so Yapfast counts it as the plugin sending on its own (messages.send.background). Editing a message you sent a moment ago is ordinary Discord use, but Discord's rate limits for edits apply, and anyone watching sees the message grow.
