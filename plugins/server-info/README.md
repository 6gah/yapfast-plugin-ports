# Server Info

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Adds Server Info to a server's menu and its header menu: a dialog with the server's icon and banner, owner, creation and join dates, boosts and level, members, channels, roles and features. Yapfast's own server card shows only the member and channel counts. Optionally the same facts go in a server's tooltip on the rail (Yapfast shows four lines, 200 characters in all). A port of Vencord's ServerInfo and BetterDiscord's ServerDetails.

**Port of** [ServerInfo](https://github.com/Vendicated/Vencord/tree/ff5810de5ac334c912321d7528d6d923d28c2db5/src/plugins/serverInfo) (Vencord, by Ven, Nuckyz, GPL-3.0-or-later); [ServerInfo](https://github.com/Equicord/Equicord/tree/main/src/plugins/serverInfo) (Equicord, by Ven, Nuckyz, GPL-3.0-or-later); [ServerDetails](https://github.com/mwittrien/BetterDiscordAddons/blob/3010da472dda22cf9744a13616a8e0b3f3a5afb2/Plugins/ServerDetails/ServerDetails.plugin.js) (BetterDiscord, by DevilBro, see the original). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Server icon and name at the top | Switch, on by default |
| Server banner | Switch, on by default. Shown under the name when the server has one. |
| Server owner | Switch, on by default. Opens the owner's profile. |
| Created | Switch, on by default |
| Joined | Switch, on by default. When your account joined. |
| Boosts and level | Switch, on by default |
| Members | Switch, on by default. What Discord last said; how many are online is not sent to plugins. |
| Channels | Switch, on by default. Text, voice and categories. |
| Roles | Switch, on by default |
| Features | Switch, on by default. Community, verified, age-restricted, two-factor rule and invite state. |
| Dates look like | As Discord shows them / 3 Mar 2024 / Mar 3, 2024 / 2024-03-03 (default: As Discord shows them). As Discord shows them is what the original does: Today at 2:05 PM, Yesterday, Last Friday, then 03/03/2024. |
| Time of day with each date | Switch, off by default |
| Facts in a server's tooltip on the rail | Switch, off by default. Reads each server once at start (answered from what Yapfast already holds, 5 servers every 0.4 s). Yapfast shows 200 characters in all, on 4 lines at most, so the first four lines you turn on win and the rest is cut. |
| Owner | Switch, off by default |
| Created | Switch, on by default |
| Joined | Switch, off by default |
| Boosts and level | Switch, on by default |
| Members | Switch, on by default |
| Channels | Switch, off by default |
| Roles | Switch, off by default |
| Features | Switch, off by default |

## Permissions

- `people.read`: reads people's profiles
- `servers.read`: reads server details

## What differs from the original

- Already in Yapfast: the server card shows the member and channel counts; the counts are repeated here only because they belong to the same list. Nothing else the plugin shows (owner, dates, boosts, features) is anywhere in Yapfast.
- The original opens a modal with a server icon, banner and a Server Info / Friends / Blocked / Ignored tab bar; ours opens Yapfast's own dialog from the same two menus (server list and server header) with the icon, name, banner and the facts as label and value rows, the owner a link to their profile.
- needs-host-API: servers.details preferred_locale, vanity_url, description, verification_level: the original's Preferred Locale, Vanity Link, description and Verification Level rows (and BetterDiscord's Language row) are left out, as Yapfast does not send them. Yapfast sends a verified/community/age-restricted/2FA/invites summary instead, shown as badges.
- needs-host-API: servers.members (a server's member ids with the account's friends, blocked and ignored): the original's Friends, Blocked Users and Ignored Users tabs listing who of them is in the server are left out.
- How many members are online is not sent to plugins (abi: servers.details), so there is no Online line. The member count is what Discord last said, and shows a dash for a server never opened this session.
- BetterDiscord's ServerDetails is a tooltip on the server tile: ours is the Rail tooltip option (off by default), which fills Yapfast's own tile tooltip with up to 4 lines and 200 characters in all, your choice of facts. Its show-only-on-Shift, tooltip delay, width and colour options are not possible (a plugin's tooltip text takes no key state, delay, width or colour; Yapfast's tooltip follows the theme). It reads each server once at start, 5 per 0.4 s, from what Yapfast already holds.
- Added: a switch for every fact in the dialog, a second set for the tooltip, the date look (Discord's own by default, as the original shows; or 3 Mar 2024, Mar 3, 2024, 2024-03-03) with an optional time of day in your computer's time zone, the icon and banner as switches.
- The created date comes from the server's id and the owner's name from Yapfast's people lookup (friends and the open member list), then the server's member profile; an owner it cannot name shows as "Unknown user" (the link still opens their profile), and a tooltip leaves the Owner line out until a name is known; a server whose details Yapfast cannot read says why in the dialog.
- Drawn with Yapfast's own dialog rows, badges and links in the theme's colours; the original's CSS (a three-column grid, 334 px banner, 48 px icon) is not copied.
- Discord's own look is written here for English only (Today at, Yesterday at, Last Friday at, then 03/03/2024 or 3/3/2024 by language): Yapfast does not give plugins the system's date formatting.

## Notes

- The server card already shows member and channel counts; this adds the rest.
