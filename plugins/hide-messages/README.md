# Hide Messages

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Hide a message, or everything in a conversation, from the menu or the hover bar, until Yapfast restarts. /unhide brings everything back. Nothing is deleted: the messages are only kept out of your view. A port of Equicord's HideMessages.

**Port of** [HideMessages](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/hideMessages) (Equicord, by yash, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Hide Popover Button | Switch, off by default. Hide the hide button in the message popover. |

## Commands

- `/unhide`: Show everything this plugin hid
- `/hidden`: Say how much is hidden

## Permissions

- `messages.filter`: can hide messages from you
- `storage`: keeps its own data

## What differs from the original

- A plugin can only keep messages out of view, so "Hide DM" hides a conversation's messages but its row stays in the sidebar.
- What is hidden is remembered through the plugin being put to sleep, and forgotten when Yapfast starts: if the instance disappears without being told, what was hidden shows again.
- The hover bar button is Yapfast's crossed-out eye icon (tooltip Hide). Hide Channel is added for server channels.
