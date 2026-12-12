# Invite Defaults

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Remembered defaults for server invites: choose the expiry, the number of uses and temporary membership once, then make an invite with them in one click from a server's or channel's menu (Quick Invite). Yapfast's Invite People dialog offers expiry and uses but forgets them each time. A port of Equicord's InviteDefaults.

**Port of** [InviteDefaults](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/equicordplugins/inviteDefaults) (Equicord, by VillainsRule, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Invite expires after | 30 minutes / 1 hour / 6 hours / 12 hours / 1 day / 7 days / Forever (default: Forever). Used by Quick Invite. |
| Invite can be used | Any number of times / 1 time / 5 times / 10 times / 25 times / 50 times / 100 times (default: Any number of times) |
| Temporary membership | Switch, off by default. People who join by it are removed when they go offline, unless a role is given. |
| Copy the link | Switch, on by default. Put the new invite's link on the clipboard. |
| Say what was made | Switch, on by default. A short note with the link. A refusal from Discord is always said. |

## Permissions

- `servers.manage`: can change servers you manage
- `servers.read`: reads server details
- `clipboard.write`: copy text to your clipboard when you click something in it

## What differs from the original

- Already in Yapfast: the Invite People dialog (crates/yapfast-iced/src/server_dialogs.rs) offers expiry and number of uses, but starts from the same values every time. This port adds only what is missing: your own remembered defaults, used by a Quick Invite row.
- The original patches Discord's own invite dialog so it opens on the saved values. Yapfast's dialog is not open to plugins, so the saved defaults make an invite directly: a Quick Invite row on a server's menu, its header's menu and a channel's menu, shown to people who may create invites. The invite link is copied (setting) and said in a note.
- A server's Quick Invite row invites to the open channel when it is in that server, else to the first channel the sidebar lists for it (a text channel before a voice one). Yapfast's own Invite People skips channels that deny invites, which the room list can't show, so when Discord refuses, the row tries the next listed channel, up to 3 in all; the channel row invites to that channel. The original uses whichever channel the dialog was opened from.
- Added: settings to copy the link and to say what was made; a refusal from Discord is always said. If the click is too old for the clipboard the link is only said. No cap is placed on any value.
- Yapfast's server menus can't be told apart by network, so the rows are gated by the Create Invite permission alone, which only a Discord server can grant.
