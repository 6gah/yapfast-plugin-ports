# Show Roles In Chat

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Shows a person's highest role beside their name in chat and in the member list, with the role's colour. Choose the highest role, the highest with a colour or their top three, hide roles (or show only some) per server from a list of the server's roles or the role's own menu, and add the server owner and user IDs. A port of Equicord's ShowRolesInChat and BetterDiscord's TopRoleEverywhere.

**Port of** [ShowRolesInChat](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/showRolesInChat) (Equicord, by lucabeyer, GPL-3.0-or-later); [TopRoleEverywhere](https://github.com/mwittrien/BetterDiscordAddons/tree/master/Plugins/TopRoleEverywhere) (BetterDiscord, by DevilBro, see the original). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Show Bots | Switch, off by default. Whether to show the highest role on bots. |
| Use Role Color | Switch, on by default. Use the role's color for the icon. |
| Beside names in chat | Switch, on by default |
| In the member list | Switch, on by default |
| Which roles | Their highest role / Top role with a colour / Their three highest roles (default: Their highest role) |
| The role's name | Switch, on by default |
| Badge style | Quiet / Plain / Accent (default: Quiet) |
| Show the server's owner as Owner | Switch, off by default. Known once the member list has shown them. |
| Show @everyone for people with no role | Switch, off by default |
| Their user ID as a badge | No / After the roles / Before the roles (default: No) |
| Look up people the member list hasn't sent | Switch, on by default. Reads their server profile from Discord, as opening their card does, a few at a time. Off, only people the member list holds get a role. |
| The roles listed on this page are | Hidden / The only ones shown (default: Hidden) |

## Permissions

- `people.read`: reads people's profiles
- `servers.read`: reads server details
- `storage`: keeps its own data

## What differs from the original

- The role's colour is the badge's words, in Yapfast's own chip, where the original draws the role's icon in that colour; the role's icon can't be drawn there. TopRoleEverywhere's BotTag style and black font have no equivalent.
- Who has which role comes from the member list and, for people it hasn't sent, their server profile, read from Discord a few at a time (you can turn that off). Until it is known, a name shows no role.
- Hidden roles are kept per server and picked from the server's role list on the plugin's page, or toggled from a role's right-click menu on a profile; a right-click on the badge itself isn't possible.
- The voice list has no plugin badges, so TopRoleEverywhere's voice place isn't there. The owner is known once the member list has shown them.
- Added: show only listed roles instead of hiding them, servers where it stays off, the three highest roles, @everyone for people with no role.
- The original's two settings (Show Bots, Use Role Color) keep its words and its order, each leading a section of the page (Which roles, How it looks); the rest of the page is the port's own, as is its list of hidden roles (the original keeps them only behind the menus).
