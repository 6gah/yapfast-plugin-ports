# Duplicate Category

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Adds a Duplicate category row to a category's menu: name the new category and copy the original's permissions to it, or leave it on the server's defaults. A port of Equicord's DuplicateCategory.

**Port of** [DuplicateCategory](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/equicordplugins/duplicateCategory) (Equicord, by lethied, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Copy permissions to start with | Switch, on by default. Whether the Copy Permissions switch in the dialog starts on. On copies the original category's permission overwrites; off gives the new category the server's default permissions. |
| Fallback name | string, default New Category. The name the dialog starts with only when the category's own name can't be read. Normally it starts on the category's name. Up to 100 characters. |

## Permissions

- `servers.read`: reads server details
- `servers.manage`: can change servers you manage

## What differs from the original

- Checked against Yapfast's own features (a category's menu: Mark as read, Mute category, Notification settings, Edit category, Delete category, Create category): there is no duplicate or clone row, so the whole plugin is ported.
- The row sits in the category's own menu, after Yapfast's own rows (Equicord's sits right after Edit Category). It shows only to people with Manage Channels, as in the original.
- The dialog is Yapfast's own: a name box, a Copy Permissions switch with the original's wording, Cancel and Create Category. Like the original it starts on the category's name. Only if that name can't be read does it start on the setting 'Fallback name' (New Category).
- Like the original, only the category and its permission overwrites are made; the channels inside it are not copied.
- Added: 'Copy permissions to start with' sets whether the switch starts on. Create waits for the permissions to arrive if they are late, and a failed create stays in the dialog with the reason. One rooms.overwrites read and one channels.create per duplicate, both only after a click; nothing is polled.
