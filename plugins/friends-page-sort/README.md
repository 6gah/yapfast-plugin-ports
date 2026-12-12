# Friends Page Sort

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Sorts the friends page by name, status, friends since or mutual servers, shows since when you have been friends and the mutual servers on each row, and lets you favorite or hide friends. A port of BetterDiscord's BetterFriendList and Vencord's SortFriendRequests and Equicord's SortFriends. Yapfast's friends page already has the Online and All tabs, a search and Pending.

**Port of** [BetterFriendList](https://github.com/mwittrien/BetterDiscordAddons/blob/368d78c137e8d6b65eb035330146ab3c8edf8d55/Plugins/BetterFriendList/BetterFriendList.plugin.js) (BetterDiscord, by DevilBro, see the original); [SortFriendRequests](https://github.com/Vendicated/Vencord/tree/ff5810de5ac334c912321d7528d6d923d28c2db5/src/plugins/sortFriendRequests) (Vencord, by Megu, GPL-3.0-or-later); [SortFriends](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/plugins/sortFriendRequests) (Equicord, by Megu, CallMeGii, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Sorting | heading |
| Sort friends by | Yapfast's order / Name / Status / Friends since / Mutual servers (default: Yapfast's order). Applies on the Online and All tabs. Yapfast's own order is kept for what the choice can't tell apart. Status: a friend counts as offline until Yapfast reports their status moving or they are in the open conversation. |
| Reverse the order | Switch, off by default. Z to A, offline first, newest friends first, fewest mutual servers first. |
| Favorites first | Switch, on by default. Adds Favorite friend to a friend's menu. Favorites sit above everyone else, sorted the same way. |
| A star after a favorite's name | Switch, on by default |
| Hiding friends | Switch, on by default. Adds Hide from friends list to a friend's menu. A hidden friend is off the Online and All tabs until you show them again here. |
| On each friend | heading |
| Since when you've been friends | Switch, on by default. After the name, with the date and how long in the tooltip. |
| The friend badge reads | The date, 3 Mar 2024 / How long, 2 years (default: The date, 3 Mar 2024) |
| Mutual servers | Switch, off by default. A count after the name, the servers in the tooltip, and a sort. Yapfast asks for one friend's profile at a time and keeps it: hundreds of friends take minutes and Discord can rate-limit the requests. |
| Seconds between two lookups | number, default 2 |

## Permissions

- `people.read`: reads people's profiles
- `relationships.read`: sees friends being added and removed, friend requests, and who Discord ranks you closest to
- `servers.read`: reads server details
- `storage`: keeps its own data
- `ui.modify`: can change Yapfast's interface

## What differs from the original

- Checked against Yapfast's own friends page (crates/yapfast-iced/src/friends/mod.rs): it has the Online, All and Pending tabs and a search, and the profile already shows 'Friends Since' and the Mutual Friends and Mutual Servers tabs (profile/full.rs). Those are not repeated. It has no sort, no per-row dates, no mutual servers on rows, no favorites and no hiding: this port adds those.
- BetterFriendList's clickable Username / Status / Date headers over the list are settings here ('Sort friends by' and 'Reverse the order'): the friends page has no header a plugin can add to. Each sort sets the friend rows' order through the friends marks (ui.mark_place order). needs-host-API: friends page header cells (clickable sort headers)
- Sort by status knows a friend's status only from the presence events Yapfast sends while the plugin runs (when a status moves) and from the open conversation's member list at start (people.members); people.friends carries no presence. A friend not heard of counts as offline, so right after start 'N around now' and the status order are short of most online friends, and the sort_by setting says so. needs-host-API: people.friends presence (each friend's online/idle/dnd/offline now)
- Sort by mutual servers needs each friend's profile. Discord has no list of them, so the port asks for one friend's profile every few seconds (a setting, 2 by default) and keeps the answers; it is off until switched on, because hundreds of friends mean hundreds of requests a Discord rate limit can refuse. 'Look up again' reads them anew.
- Friends since is the date after the name (or how long, a setting) with the full date in the row's tooltip, from the friends list's own dates; the original's Date column and 'Adds Relationship Date' are the same idea on one badge. Equicord's 'Added - date' subtext line is the badge.
- Favorites are a star and the top of the list rather than BetterFriendList's Favorites tab; hidden friends are off the list until shown again from the plugin's page, not a Hidden tab. needs-host-API: custom tabs on the friends page (Favorites, Hidden, Blocked, Ignored)
- Not ported: the Blocked and Ignored tabs and the friend, blocked and request counts on the tabs (BetterFriendList's 'Adds total Amount', 'Adds Blocked Category', 'Adds Ignored Category'). needs-host-API: custom tabs on the friends page and tab counts. The plugin's page shows how many friends are around, favorites and hidden instead.
- Not ported: sorting friend requests by date and the dates on requests (Vencord SortFriendRequests, Equicord SortFriends' showDates). The Pending page takes no marks. needs-host-API: friend marks on the Pending (requests) page, order and badges
- relationships.write is not asked for: nothing here adds, accepts or removes friends.
- Dates, badges and the favorite star are Yapfast's own friend-row badges in the theme's tones; nothing is drawn in a colour of the plugin's own.
