# Server List Indicators

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Adds an online friend count and a server count to the server list: a button each at the rail's foot with the number in its pill and the words in its tooltip ("12 online", "34 servers"). Choose which show, which statuses count as online, and how often the count is read. A port of Vencord's ServerListIndicators.

**Port of** [ServerListIndicators](https://github.com/Vendicated/Vencord/tree/ff5810de5ac334c912321d7528d6d923d28c2db5/src/plugins/serverListIndicators) (Vencord, by Rini, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Mode | Only online friend count / Only server count / Servers and friends (default: Only online friend count). What the server list shows: only the online friend count, only the server count, or both. |
| Count idle friends as online | Switch, on by default. Discord's own count is everyone not offline. |
| Count Do Not Disturb friends as online | Switch, on by default |
| Read the count every (seconds) | slider, default 60. Discord says when a friend's status moves only for the open conversation's members, so the plugin reads who is online on a timer. Each read is one call per 200 friends. |

## Permissions

- `people.read`: reads people's profiles
- `servers.read`: reads server details
- `ui.modify`: can change Yapfast's interface

## What differs from the original

- Checked: not built in (searched crates/yapfast-iced/src/rail, sidebar, settings pages): the rail shows no friend or server count.
- The original draws two lines of small uppercase text above the server list ("12 ONLINE", "34 SERVERS"). Yapfast's rail takes buttons, not text, so each count is one of the plugin's own rail buttons at the rail's foot, with the number in its pill and the words ("12 online", "34 servers") as its label and tooltip. Pressing a button reads the count again. The pill is drawn in the host's own pill colour, not the plugin's tone.
- The original counts friends whose status is not offline from Discord's presence store. Yapfast tells a plugin about a status change only for the open conversation's members, so the plugin asks each friend's sign-in clients with people.platforms (one call per 200 friends) on a timer (60 seconds by default, 15 to 600) and counts a friend with any client online, idle or Do Not Disturb.
- The original's server count adds pending server join requests to the servers you are in; Yapfast has no join request list, so it is the servers you are in.
- Added: idle and Do Not Disturb friends can be left out of the count, and how often it is read can be chosen.
- Cost: one servers.list and one people.friends per read, plus one people.platforms per 200 friends, every refresh interval; nothing between reads.
