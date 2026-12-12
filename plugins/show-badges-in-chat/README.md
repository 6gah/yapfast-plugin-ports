# Show Badges In Chat

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Shows a person's badges beside their name in chat, the member list and the DM list: Discord's profile badges (Nitro, HypeSquad, Early Supporter and the rest) and the Vencord and Equicord donor and contributor badges, each kind shown or hidden and put in order. A port of Equicord's and BetterDiscord's ShowBadgesInChat.

**Port of** [ShowBadgesInChat](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/showBadgesInChat) (Equicord, by Inbestigator, KrystalSkull, GPL-3.0-or-later); [ShowBadgesInChat](https://betterdiscord.app/plugin/ShowBadgesInChat) (BetterDiscord, see the original). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Show badges in | heading. Where the badges are drawn: beside the name in chat, in the member list and in the DM list. |
| Chat | Switch, on by default. Beside the author's name on a message. |
| Member list | Switch, on by default. Beside a person's name in the server's member list. |
| DM list | Switch, on by default. Beside the name of a one-to-one DM in the sidebar. |
| Badge layout | heading. Which kinds of badge show, and in what order: the lowest position comes first, equal ones keep the order listed here. |
| Show equicord donor badges | Switch, on by default. Equicord donor badges (HypeSquad-style pictures from badge.equicord.org) beside the name. |
| Equicord donor badges: position | integer, default 0. Where these badges stand in the row, lowest first. |
| Show equicord contributor badge | Switch, on by default. The Equicord favicon beside people who wrote an Equicord plugin. |
| Equicord contributor badge: position | integer, default 1. Where these badges stand in the row, lowest first. |
| Show vencord donor badges | Switch, on by default. Vencord donor badges (from badges.vencord.dev) beside the name. |
| Vencord donor badges: position | integer, default 4. Where these badges stand in the row, lowest first. |
| Show vencord contributor badge | Switch, on by default. Vencord's contributor badge beside people who wrote a Vencord plugin. |
| Vencord contributor badge: position | integer, default 5. Where these badges stand in the row, lowest first. |
| Show discord profile badges | Switch, on by default. Discord profile badges: HypeSquad, Discord Staff, Early Supporter, Bug Hunter and the rest. Which ones is under Discord badges below. |
| Discord profile badges: position | integer, default 6. Where these badges stand in the row, lowest first. |
| Show nitro badge | Switch, on by default. The Nitro badge Discord's profile shows (with the months subscribed). |
| Nitro badge: position | integer, default 7. Where these badges stand in the row, lowest first. |
| Discord badges | heading. Which of Discord's profile badges show, and where: everywhere, only in chat, only in the member list, only in the DM list, a pair of them, or nowhere. |
| Discord staff | Everywhere / Chat only / Member list only / DM list only / Chat and member list / Chat and DM list / Member list and DM list / Nowhere (default: Everywhere) |
| Partnered server owner | Everywhere / Chat only / Member list only / DM list only / Chat and member list / Chat and DM list / Member list and DM list / Nowhere (default: Everywhere) |
| Moderator programs alumni | Everywhere / Chat only / Member list only / DM list only / Chat and member list / Chat and DM list / Member list and DM list / Nowhere (default: Everywhere) |
| HypeSquad events | Everywhere / Chat only / Member list only / DM list only / Chat and member list / Chat and DM list / Member list and DM list / Nowhere (default: Everywhere) |
| HypeSquad bravery | Everywhere / Chat only / Member list only / DM list only / Chat and member list / Chat and DM list / Member list and DM list / Nowhere (default: Everywhere) |
| HypeSquad brilliance | Everywhere / Chat only / Member list only / DM list only / Chat and member list / Chat and DM list / Member list and DM list / Nowhere (default: Everywhere) |
| HypeSquad balance | Everywhere / Chat only / Member list only / DM list only / Chat and member list / Chat and DM list / Member list and DM list / Nowhere (default: Everywhere) |
| Discord bug hunter | Everywhere / Chat only / Member list only / DM list only / Chat and member list / Chat and DM list / Member list and DM list / Nowhere (default: Everywhere) |
| Early verified bot developer | Everywhere / Chat only / Member list only / DM list only / Chat and member list / Chat and DM list / Member list and DM list / Nowhere (default: Everywhere) |
| Early supporter | Everywhere / Chat only / Member list only / DM list only / Chat and member list / Chat and DM list / Member list and DM list / Nowhere (default: Everywhere) |
| Active developer | Everywhere / Chat only / Member list only / DM list only / Chat and member list / Chat and DM list / Member list and DM list / Nowhere (default: Everywhere) |
| Server booster | Everywhere / Chat only / Member list only / DM list only / Chat and member list / Chat and DM list / Member list and DM list / Nowhere (default: Everywhere) |
| Quest badges | Everywhere / Chat only / Member list only / DM list only / Chat and member list / Chat and DM list / Member list and DM list / Nowhere (default: Everywhere) |
| Originally known as | Everywhere / Chat only / Member list only / DM list only / Chat and member list / Chat and DM list / Member list and DM list / Nowhere (default: Everywhere) |
| Supports commands | Everywhere / Chat only / Member list only / DM list only / Chat and member list / Chat and DM list / Member list and DM list / Nowhere (default: Everywhere) |
| Other Discord badges | Everywhere / Chat only / Member list only / DM list only / Chat and member list / Chat and DM list / Member list and DM list / Nowhere (default: Everywhere) |
| Badge cache | heading. Each person's Discord badges are asked of Discord once and kept for 30 days. |
| Reset the cached badge data | Switch, off by default. Turn on to forget every kept badge and ask again; it turns itself off. |

## Permissions

- `people.read`: reads people's profiles
- `servers.read`: reads server details
- `channels.decorate`: marks, explains or hides rows in your channel list, the people in voice channels and the room in split view, and hears rows you drag beside the conversation
- `storage`: keeps its own data
- `network`: connects to the sites it lists, and can have Discord open links to them as you
- `images.web`: shows pictures from the sites it lists
- hosts: `badges.vencord.dev`, `badge.equicord.org`, `equicord.org`

## What differs from the original

- The badge pictures are drawn by Yapfast: Discord's own pictures from its CDN through Yapfast's picture store, and the Vencord and Equicord donor pictures from the hosts those lists name. This needed a small host addition (a badge may carry pictures, each with its own words on hover); a host without it refuses the badges and shows none.
- Discord's profile badges come from Yapfast's own profile read (`people.badges`), the badges Discord's profile card shows, with Discord's own names on hover, asked as BetterDiscord's queue asks for profiles (one person at a time, the next a second after the answer, a request given up after 30 seconds) and kept for 30 days as BetterDiscord's cache is. Each person is asked once and their badges reused on every message and row after that. The people on screen in chat and the member list are asked first, and the DM list asks only for its first 20 rows (BetterDiscord asks only for the rows it draws). A row shows no badges, and keeps no room for them, until they are known, as BetterDiscord's. Equicord reads the badge flags and the Nitro tier from the user object, which a plugin doesn't see; Discord's profile list is a superset, so the badges BetterDiscord shows beyond them (Active Developer, Server Booster, quests, Originally known as) are in the `Discord profile badges` kind, each with its own `where` setting as BetterDiscord's per-badge chat, member list and DM list columns are.
- The layout row where badges are dragged to order and clicked to hide is a position number and a show switch for each of the six kinds (Equicord's own six, with its default positions); equal positions keep Equicord's order. Plugin settings can't draw a drag row.
- BetterDiscord's three per-badge columns (chat, member list, DM list) are one `where` choice for each Discord badge, and its three header switches are `Show badges in`.
- The DM list shows badges on one-to-one DMs only (a group DM has no one person), and the member list shows what the member list asks for: scrolled into view.
- Not in this port, on purpose: the more-user-tags port draws staff, bot and role tags (OWNER, ADMIN, MOD, BOT, the top role), and show-roles-in-chat draws role names; the first version of this port invented those as its own badges, which the original never had and which doubled up with more-user-tags. They and their four switches are gone; the old keys are ignored.
- BetterDiscord's `Reset cached Badge Data` button is a switch that turns itself off after it clears the cache.

## Notes

- Equicord's contributor lists are its `Devs` and `EquicordDevs` ids as of commit 8d63e96 (src/ids.rs); a later contributor shows after the list is refreshed in a new version of this port.
