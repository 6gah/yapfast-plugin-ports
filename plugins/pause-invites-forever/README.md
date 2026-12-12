# Pause Invites Forever

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Adds the option to pause a server's invites with no end, and to let them in again. Yapfast's Security Actions pauses for 1 to 24 hours only. Warning: while invites are paused no one can join the server by an invite link, and nothing lifts the pause until you do. Only Resume Invites lifts it; Yapfast's own Enable Invites (Server Settings > Invites > Security Actions) lifts only the 1 to 24 hour pause. A port of Vencord's PauseInvitesForever.

**Port of** [PauseInvitesForever](https://github.com/Vendicated/Vencord/tree/ff5810de5ac334c912321d7528d6d923d28c2db5/src/plugins/pauseInvitesForever) (Vencord, by Dolfies, amia, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Say so when invites are paused or resumed | Switch, on by default. A short note naming the server. A refusal from Discord is always said. |

## Permissions

- `servers.manage`: can change servers you manage
- `ui.modify`: can change Yapfast's interface

## What differs from the original

- Already in Yapfast: Server Settings > Invites > Security Actions (Pause Invites / Enable Invites) pauses invites for 1, 2, 4, 6, 12 or 24 hours (core/application/server_settings/invites.rs PAUSE_HOURS) but its Enable Invites button lifts only that timed pause, never an indefinite one (it does not remove the INVITES_DISABLED feature). This port adds what is missing: a pause with no end, and Resume Invites, the only way back in Yapfast.
- The original adds a 'Pause Indefinitely.' link inside Discord's own pause-invites sheet. Yapfast's dialog is not open to plugins, so the same two choices are server menu rows (Pause Invites Indefinitely, Resume Invites) on a server's right-click menu and its header menu, shown to people who have Manage Server. Both rows always show; the original offers Pause only when the feature isn't set yet (needs-host-API: menu when.server_feature (INVITES_DISABLED)).
- The original checks Manage Roles before showing its link, which is not what Discord needs to change the server's features; the rows here ask for Manage Server and Discord's own answer decides.
- Added: Resume Invites is always available (no switch to hide it, so nobody is left with no way to lift the pause inside Yapfast), a setting to turn off the done note (a refusal is always said), and a warning in the description: no one can join by an invite link until you resume. No cap is placed on it.
- Uses servers.set_invites_disabled (adds or removes the INVITES_DISABLED feature, other features kept); the original sends the same feature list in a PATCH of the server.
- Yapfast's server menus can't be told apart by network (the host reads a server's network as Matrix for `when.network`), so the rows are gated by Manage Server alone, which only a Discord server can grant.
