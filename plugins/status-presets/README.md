# Status Presets

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Remember your custom statuses and set them again with one click or a command: /status Lunch. Presets live in settings or are saved from a command, can carry an emoji and clear themselves after a while, and show as buttons on the plugin's page. A port of Equicord's StatusPresets and BetterDiscord's CustomStatusPresets.

**Port of** [StatusPresets](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/statusPresets) (Equicord, by iamme, GPL-3.0-or-later); [CustomStatusPresets](https://betterdiscord.app/plugin/CustomStatusPresets) (BetterDiscord, by DevilBro, see the original). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Presets | A list: Name, Emoji, Status, Clear after, Minutes, for "after the minutes set", Status, On. Each preset: its emoji and status text, when it clears, the online status set with it, and a switch (off, it isn't offered), as CustomStatusPresets' list. Presets saved with /status-save show above too; remove those with /status-delete. |
| Show the presets on this page | Switch, on by default |

## Commands

- `/status name`: Set one of your status presets
- `/status-save name text emoji? minutes?`: Save a status as a preset
- `/status-delete name`: Remove a preset you saved with /status-save
- `/status-list`: List your presets
- `/status-clear`: Clear your custom status

## Permissions

- `presence.write`: changes your status
- `storage`: keeps its own data

## What differs from the original

- Discord's own status editor can't be extended by a plugin, so presets are set with /status and from rows on the plugin's page in settings, each its emoji and status text as the original's submenu shows them. Yapfast has no slot over the account yet.
- Emoji is a plain emoji; a custom server emoji can't be chosen.
- Presets are kept in settings, or saved with /status-save.
- Each preset has CustomStatusPresets' Clear after (Never, Today, 0.5h, 1h, 4h, 24h, or the minutes you set), its online status, and its on/off switch. Presets are rows of the settings list, in its order; they can't be dragged to reorder.
