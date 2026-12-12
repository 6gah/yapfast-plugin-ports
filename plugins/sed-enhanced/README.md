# Sed Enhanced

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Send s/find/replace/ to edit your last message, or the one you are replying to: with a choice of separators (/ | $ # @ !), the flags g i m s, and r to switch between plain text and regular expressions. A replacement that leaves nothing deletes the message. /sed does the same from a command. Heads up: editing as you type a message goes through the permission that lets a plugin act without a click. A port of Equicord's SedEnhanced.

**Port of** [SedEnhanced](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/sedEnhanced) (Equicord, by dawn, Willow, kat, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Regular expressions by default | Switch, off by default. Turns the r flag round: with this on, r means plain text and leaving it out means a regular expression. |

## Commands

- `/sed expression`: Edit your last message with s/find/replace/flags

## Permissions

- `messages.intercept`: can change what you send
- `messages.read`: reads your messages
- `messages.send`: can send messages as you
- `messages.send.background`: sends messages automatically, without you doing anything. Automated sending can get your Discord account banned.
- `servers.read`: reads server details

## What differs from the original

- Your recent messages are remembered from the events the plugin sees and one page of history when a conversation opens, because a send hook has 25 ms; a message older than that page can't be edited this way.
- Yapfast shows the reason a send was stopped, so the hint "Edited your message" appears where you typed.
- Added: /sed, which does the same from a command.

## Notes

- Editing while you type a message counts as the plugin acting on its own in Yapfast, so it asks for the permission that allows that (messages.send.background); it only ever edits or deletes your own messages and only when you send an s/…/…/ line.
