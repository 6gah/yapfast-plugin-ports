# New Server Settings

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Mutes every server you join the moment you join it, always or for a while, so a new server never pings you before you've chosen to hear from it. A port of Vencord's NewGuildSettings.

**Port of** [NewGuildSettings](https://github.com/Vendicated/Vencord/tree/main/src/plugins/newGuildSettings) (Vencord, by Glitch, Nuckyz, carince, Mopi, GabiRP, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Guild | Until you unmute it / For one hour / For one day / Never (default: Until you unmute it). Mute Guild automatically |
| Say when a server was muted | Switch, on by default |

## Permissions

- `servers.read`: reads server details
- `notifications.manage`: can mute and mark things read

## What differs from the original

- Mutes the server, and nothing else: Yapfast gives plugins no calls for the original's other settings (suppress @everyone and role mentions, mobile push, hide muted channels, message notification level).
- Added: mute for an hour or a day instead of for good, and the plugin's own "Apply NewGuildSettings" row in a server's menu, which mutes that server now. To leave a server alone, turn the plugin off there (a server's menu, Plugins).
