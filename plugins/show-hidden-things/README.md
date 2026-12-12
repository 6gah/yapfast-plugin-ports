# Show Hidden Things

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Shows things Discord only shows to moderators, whatever your permissions: the clock on timed-out members (on their messages) and a server's paused or switched-off invites on its tile in the server list, with the server's age restriction and 2FA requirement if you want them. Yapfast already shows the timeout clock when you may time the member out; this adds it for everyone else. A port of Vencord's and Equicord's ShowHiddenThings.

**Port of** [ShowHiddenThings](https://github.com/Vendicated/Vencord/tree/ff5810de5ac334c912321d7528d6d923d28c2db5/src/plugins/showHiddenThings) (Vencord, by Dolfies, GPL-3.0-or-later); [ShowHiddenThings](https://github.com/Equicord/Equicord/tree/main/src/plugins/showHiddenThings) (Equicord, by Dolfies, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Show Timeouts | Switch, on by default. Show a clock beside the name of a member who is timed out, on their messages. |
| Clock written as | Clock only / Clock and Timed out (default: Clock only) |
| Also where Yapfast shows it | Switch, off by default. Yapfast already draws its own clock on messages when you may time the member out. Turn this on to add this clock there too. |
| Show Invites Paused | Switch, on by default. Say on a server's tile in the server list when its invites are paused or switched off. |
| Pause written as | Until 3 Dec 14:05 / 2h 13m left (default: Until 3 Dec 14:05) |
| Badge on the tile | Switch, off by default. A small pill at the tile's corner (Paused or Off) as well as the words on hover. It takes the corner the server's own count uses. |
| Age-restricted servers | Switch, off by default. Add Age-restricted to a server's tile on hover. |
| Servers that need 2FA | Switch, off by default. Add Two-factor authentication needed for moderators to a server's tile on hover. |
| Read servers again | Every 30 minutes / Every hour / Every 6 hours (default: Every hour). Each server is read once at start, and the open server each time you open it. A paused invite that ends is dropped from the tile within five minutes. |

## Permissions

- `people.read`: reads people's profiles
- `servers.read`: reads server details
- `storage`: keeps its own data

## What differs from the original

- Already in Yapfast: the timeout clock before a message author's name, shown only when the account may time that member out (iced/message/mod.rs:183, 1302-1323), which is the Discord client's own rule. Yapfast's member list already draws the clock beside every timed-out member's name, for everyone (members.rs:2439), so this plugin adds nothing there. On messages it shows the clock to everyone else; where Yapfast draws its own, nothing is added unless Also where Yapfast shows it is on, so the clock is not doubled. Whether you may time out is read from the server's permissions in servers.list (Administrator or Moderate Members), not from whether you outrank that member, so a moderator who does not outrank them still sees only Yapfast's own rule (nothing).
- The clock is a badge of ours, after the name on the author line, with Discord's wording of when it ends in its tooltip; Yapfast's own clock and tooltip text cannot be changed or reached by a plugin. The badge takes the warning tone, not red (author badges refuse the danger tone).
- Timeouts come from the open conversation's member list (people.members, timed_out_until), read when a conversation opens, when people join or leave, and once a minute. Someone not in that list (a large server sends its members a part at a time) shows no clock. This is the same reading as Show Timeout Duration, which adds the time left; run one of the two, or both clocks show.
- Invites paused: Discord shows a server's paused invites as a tooltip on the server list only to people who manage the server. Ours is the server tile's tooltip (up to 4 lines, 200 characters) read from servers.details (invites_paused_until, invites_disabled), with an optional Paused or Off pill at the tile's corner. Server Info's Rail tooltip option also writes tile tooltip lines: with both on, the lines of both plugins show one after the other under the server's name. The corner pill is first-come: when both plugins put a pill on the same server, the first one keeps the corner.
- Added: Age-restricted and Two-factor authentication needed for moderators lines on the same tile (servers.details age_restricted and mfa), both off by default, a choice of Until 3 Dec 14:05 or 2h 13m left, how often the servers are read again, and a server picker for where the clock and tiles show. A paused invite that ends is dropped from its tile within five minutes.
- Left out: Vencord's Show Mod View, which opens Discord's member mod-view menu item in every server and on yourself. Yapfast has no Mod View menu entry to unlock (the Mod View plugin of this collection is its own panel, opened from a member's menu), and a plugin cannot change Yapfast's permission checks. The original's search terms also name DisableDiscoveryFilters, which this plugin does not contain in either Vencord or Equicord.
- Read cost: at start one servers.list and one servers.details per server (5 every 0.4 s, from what Yapfast already holds), then each server again every hour (30 min or 6 h as chosen) and when a server-tile setting changes, the open server each time it is opened (not twice within 30 seconds), and the member list once a minute (the rows are drawn again only when someone's timeout starts or ends) and on joins and leaves. Nothing goes to the network.

## Notes

- It only shows what Yapfast is told; it does not change any permission and sends nothing.
