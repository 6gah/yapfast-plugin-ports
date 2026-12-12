# Silent Message Toggle

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

A switch beside the composer that sends your messages as @silent, so nobody gets a notification. It can turn itself off after one message, stay on, or start on. A port of Vencord's SilentMessageToggle.

**Port of** [SilentMessageToggle](https://github.com/Vendicated/Vencord/tree/main/src/plugins/silentMessageToggle) (Vencord, by Nuckyz, CatNoir, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Remember the switch per conversation | Switch, off by default. Each conversation has its own switch, kept over restarts. |
| Keep the switch | Don't persist / Across channels / Across restarts (default: Don't persist). How to persist the silent message toggle state: not at all (reset on channel change), across channels, or across channels and restarts. |
| Automatically disable after sending | Switch, on by default. Automatically disable the silent message toggle again after sending one. |
| Start with the switch on | Switch, off by default |
| Show the composer switch | Switch, on by default |
| Say when it turns on or off | Switch, off by default |
| After a silent message | Turn the switch off / Keep it on (default: Turn the switch off). Replaced by Automatically disable after sending; kept so a saved choice moves over once. |

## Keybinds

- Turn silent sending on or off (Settings → Keybinds)

## Permissions

- `messages.intercept`: can change what you send
- `keybinds`: offers actions you can bind to keys; it never sees your keys
- `servers.read`: reads server details
- `storage`: keeps its own data

## What differs from the original

- Added: a keybind, a per-conversation switch, start-on, and a toast when it changes.
- Keep the switch is Equicord's three-way choice (Vencord's Persist state is its first two); it is greyed out while the switch is kept per conversation.
- The switch is Yapfast's bell icon beside the composer's own buttons: the plain bell while silent sending is on and the struck bell while it is off, as the original draws them. The strike is the icon's shape; Yapfast draws an icon button's glyph in one ink, so it is not red.

## Notes

- Yapfast already sends a message that starts with @silent without notifications; the plugin only adds it.
