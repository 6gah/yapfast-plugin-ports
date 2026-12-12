# Export Messages

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

A message's menu row that saves the message to a file you choose, and /export-messages that saves the last messages of the conversation on screen, as plain text, Markdown or JSON. A port of Equicord's ExportMessages. Similar: Copier (copies message details to the clipboard).

**Port of** [ExportMessages](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/exportMessages) (Equicord, by veygax, dat_insanity, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| File format | Plain text (.txt) / Markdown (.md) / JSON (.json) (default: Plain text (.txt)) |
| Include message and author IDs | Switch, off by default |
| List attachments | Switch, on by default |
| Export Contacts | Switch, off by default. Export a list of friends to a file. Adds an Export button under these settings, as Yapfast's friends tab has no place for a plugin's button. |

## Commands

- `/export-messages count?`: Save the last messages of this conversation to a file

## Permissions

- `messages.read`: reads your messages
- `servers.read`: reads server details
- `files.save`: saves files where you choose
- `people.read`: reads people's profiles

## What differs from the original

- The file goes where you choose in the save dialog; the original saves without asking and can open it afterwards.
- Added: /export-messages for the last messages of the conversation on screen, and Markdown and JSON as well as plain text.
- "Message exported successfully as …" and "Failed to export message" are toasts, not desktop notifications.
- Export Contacts saves the list (friends and blocked people by username, in the original's shape) as a file from a button on the plugin's page, not to the clipboard from a button in the friends tab; incoming and outgoing friend requests stay empty, as Yapfast doesn't list them for plugins.
- Not here: Open File After Export, as a plugin can't open the file it saved.
