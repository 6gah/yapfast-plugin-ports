# Keep Current Channel

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Opens the channel you were in when you last closed Yapfast. A port of Vencord's KeepCurrentChannel (also in Equicord).

**Port of** [KeepCurrentChannel](https://github.com/Vendicated/Vencord/tree/ff5810de5ac334c912321d7528d6d923d28c2db5/src/plugins/keepCurrentChannel) (Vencord, by Nuckyz, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Open the last channel on start | Switch, on by default. When Yapfast has signed in, opens the channel you last had open, once. Off keeps remembering but opens nothing. |
| Remember direct messages | Switch, on by default. A DM or group DM you left Yapfast on is opened again, not only a server's channel. |
| Remember threads | Switch, on by default. A thread you left Yapfast on is opened again. |

## Permissions

- `servers.read`: reads server details
- `storage`: keeps its own data
- `startup.open`: opens a conversation or page of its choice when Yapfast starts

## What differs from the original

- Checked against Yapfast's own features: Yapfast remembers the last channel of each section while it runs but doesn't open the one you closed it on at the next start (settings/pages/advanced.rs only lists open at startup and start minimized), so the whole plugin is ported.
- The original also keeps the channel across Discord's Switch Accounts; Yapfast has no account switching a plugin can see, so only the restart half applies.
- startup.open lets a plugin open one room without a click in the first minute after Yapfast starts, so the saved channel is opened once at start (when the account is signed in; else when it signs in). A room that was deleted, or you can no longer see, is forgotten. Opening a second time later would need a click, so a reconnect does not move you.
- Added: Open the last channel on start, Remember direct messages and Remember threads switches (the original has no settings); the original's Favorites section has no counterpart in Yapfast.
