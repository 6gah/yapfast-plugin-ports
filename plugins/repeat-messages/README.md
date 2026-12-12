# Repeat Messages

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Adds Repeat and Repeat as reply to a message's menu: send the same text again, or put it in the message box as a reply. A port of Equicord's RepeatMessages.

**Port of** [RepeatMessages](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/repeatMessages) (Equicord, by Tolgchu, thororen, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Show the Repeat button on the message hover bar | Switch, on by default |
| List attachment names under the text | Switch, on by default |

## Permissions

- `messages.read`: reads your messages
- `messages.send`: can send messages as you
- `servers.read`: reads server details

## What differs from the original

- The original repeats as a reply when Shift is held. A menu row can’t read modifier keys, so there are two rows, Repeat and Repeat as reply.
- The original lists the attachments’ links. A plugin is never given a file’s link (only a reference), so this lists their names.
- Repeat as reply puts the text in the message box with the reply already set, to send or change: a plugin's own send can't be a reply, so there is no sending it at once.

## Notes

- Repeating a message sends it as you, and goes through the five-messages-in-ten-seconds rate limit all plugin sends share.
