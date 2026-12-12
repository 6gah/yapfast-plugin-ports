# Edit Servers

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Rename a server, give it another icon or tint on your rail, for your eyes only. Right-click a server, Local server settings, or pick one on the plugin's page. Discord and everyone else keep seeing the real name and icon. Yapfast has no local server rename of its own (its Edit Server Profile and folder names are saved on your Discord account). The new name and icon show on the rail tile (tooltip, initials, picture); Yapfast gives plugins no way to change them in headers, the quick switcher or invites. A port of BetterDiscord's EditServers.

**Port of** [EditServers](https://betterdiscord.app/plugin/EditServers) (BetterDiscord, by DevilBro, see the original). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Server list | Switch, on by default. Show the changed names, icons and tints on the server rail. Off, the rail shows every server as Discord names it and your changes stay saved. |
| Add original tooltip | Switch, on by default. Hovering over a renamed server on the rail also says the name Discord gives it. |

## Permissions

- `servers.read`: reads server details
- `storage`: keeps its own data
- `ui.modify`: can change Yapfast's interface

## What differs from the original

- Checked, not built in: Yapfast has no local server rename or icon (its Edit Server Profile and folder names and colours are saved on your Discord account for everyone, and 'Server nickname' is your own nickname in a server). Hide Servers only hides. So this adds a local name, icon and tint for any server.
- The new name and icon show on the server's tile on the rail (its tooltip, initials and picture), nowhere else. BetterDiscord's other places (server header, invites, chat welcome message, mutual servers, recent mentions, quick switcher) have no switch here because Yapfast gives a plugin no way to change them: needs-host-API: server name override in headers, menus, quick switcher, invites and mutual servers (ui.mark_place place=server name only reaches the rail). Only its Server List switch is kept.
- The original's server banner, its remove-icon and remove-banner switches and its Acronym field are not ported: needs-host-API: server banner override (servers.details is read-only, ui.mark_place has no banner), ui.mark_place icon clear (an empty icon means no change), and ui.mark_place initials separate from name (the tile's initials follow the new name).
- The icon must be a picture on Discord's CDN (cdn.discordapp.com or media.discordapp.net), as the host's rail loads only those. A local file needs uploading to Discord first. Anything else is not kept, and Save says so. BetterDiscord takes any address.
- BetterDiscord's tooltip colours (background and text) are one Server Colour here: Yapfast's tint on the tile while it sits in an open folder (a user-chosen colour, so it is the one hard-coded colour; everything else follows the theme).
- 'Add original tooltip' puts 'Originally <name>' under the new name when you hover the tile, as the original shows the real name when hovering the changed header.
- Yapfast's server menu has no submenus, so BetterDiscord's Local Server Settings submenu is two rows, Local Server Settings and Reset Local Server Settings (the second does nothing for a server you never changed; the original greys it out). Both are in the rail menu and the server-header menu; no confirm, as shift-click in the original.
- The page lists Changed Servers (each with Edit and Remove), a picker of your servers by name and picture (two servers with the same name show their id too), kept up to date when you join or leave a server, and Reset all, which asks first. The window has a Server tab (name, icon) and a Colour tab.

## Notes

- Yapfast marks a rail tile when the plugin says so; a server the account left keeps its saved edit but nothing is drawn for it.
