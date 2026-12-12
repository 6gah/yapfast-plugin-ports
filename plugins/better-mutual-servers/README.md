# Better Mutual Servers

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Yapfast already lists the mutual servers on a profile, with each server's icon and their nickname there. This adds what that list lacks: when they joined each server, their roles in it (with a round dot in each role's colour) and an order, in a dialog from their menu. Each server is one profile lookup to Discord, made one at a time. A port of Equicord's BetterMutualServers.

**Port of** [BetterMutualServers](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/betterMutualServers) (Equicord, by Z1xus, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Each server's icon | Switch, on by default |
| When they joined each server | Switch, on by default |
| Roles shown before +N | integer, default 2. The rest are named when the pointer rests on +N. |
| A coloured dot for each role | Switch, on by default |
| Order | As Discord lists them / By name / Joined earliest first / Most roles first (default: As Discord lists them) |

## Permissions

- `people.read`: reads people's profiles
- `servers.read`: reads server details

## What differs from the original

- Yapfast already lists mutual servers: a '2 Mutual Servers' line with their icons on the profile card, and a 'Mutual Servers' tab on the full profile with each server's icon, name and the person's nickname there, a click opening the server's card (profile/body.rs mutual_line, profile/full.rs servers tab). So this port draws no second list on the profile and no nickname; it adds only what that list lacks: when they joined each server, their roles in it, and the order.
- Yapfast's list isn't a plugin's to add lines to, so the join dates and roles are in a dialog from the person's menu ('Mutual servers and roles'), not under each row of the profile's own list as in the original. Each row has the server's icon and name so the rows can be told apart.
- Server icons are drawn as pictures from Discord's CDN, at the size of a line of text.
- Each server's join date and roles come from Discord's profile of the person in that server, one request per server, asked one at a time and only for the page shown (18 servers a page), where the original asks Discord's gateway for the members.
- Added: how many roles show before +N (the original always shows 2), join dates on or off, and the order: as listed, by name, joined earliest first or most roles first.
- Removed from the first port: the profile section and its 'Read join dates and roles' setting, and the nickname setting, which repeated what Yapfast's own Mutual Servers list shows.
