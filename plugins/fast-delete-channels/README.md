# Fast Delete Channels

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

A key shows a trash button on the channel list's rows; pressing one deletes that channel at once. A port of Equicord's FastDeleteChannels.

**Port of** [FastDeleteChannels](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/equicordplugins/fastDeleteChannels) (Equicord, by thororen, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Show the trash buttons | Switch, off by default. A trash button on each channel row of the list. The key in Settings > Keybinds (Ctrl+Shift+Z) flips this switch, as the original's key shows its icon. |
| Ask before deleting | Switch, off by default. The original deletes at once with no question. On shows Yapfast's confirmation first. Deleting a channel can't be undone. |
| Mark every server's channels | Switch, off by default. Off marks only the open server's channels, which keeps the list light. |
| Say what happened | Switch, on by default. A note when a channel is deleted or Discord refuses. |

## Keybinds

- Show or hide the trash buttons (Settings → Keybinds)

## Permissions

- `keybinds`: offers actions you can bind to keys; it never sees your keys
- `servers.read`: reads server details
- `servers.manage`: can change servers you manage
- `channels.decorate`: marks, explains or hides rows in your channel list, the people in voice channels and the room in split view, and hears rows you drag beside the conversation

## What differs from the original

- Checked against Yapfast's own features: a channel's menu has Delete Channel with Yapfast's confirmation (place_menus.rs), but there is no quick trash button on the channel list's rows, so the plugin is ported.
- The original shows a red trash icon on each row while a key (Ctrl+Shift+Z by default, any key with Ctrl, Shift and Alt switches) is HELD. A plugin hears a keybind once, not its release, so the key in Settings > Keybinds (default Ctrl+Shift+Z) flips the Show the trash buttons switch instead, and the original's key, Ctrl, Shift and Alt settings are gone: you set the keys in Keybinds.
- The trash is a button on the channel list's rows (ui.mark_row), drawn like Create invite and Open chat while the pointer is on the row, for the open server's channels (a switch marks every server's). The original draws it only for channels you have Manage Channels on; the row doesn't know that, so Discord's refusal is shown in a note. Threads' rows and categories get no button: a thread's row isn't one a plugin can mark apart.
- The original deletes with no question. That stays the default; Ask before deleting shows a confirmation first. Deleting a channel can't be undone.

## Notes

- Deleting a channel can't be undone and the default asks nothing: turn on Ask before deleting if you want a question first.
