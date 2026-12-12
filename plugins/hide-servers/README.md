# Hide Servers

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Hide servers and folders from the server rail with a right click (Hide server, Hide folder). A Hidden servers button at the foot of the rail shows how many are hidden and brings them back one by one or all at once. A port of Equicord's HideServers and BetterDiscord's ServerHider.

**Port of** [HideServers](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/equicordplugins/hideServers) (Equicord, by bep, Panniku, GPL-3.0-or-later); [ServerHider](https://github.com/mwittrien/BetterDiscordAddons/blob/c561c50fadf8ce7e7862e6a090e48196f6069b9b/Plugins/ServerHider/ServerHider.plugin.js) (BetterDiscord, by DevilBro, see the original). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Show how many are hidden on the button | Switch, on by default. The Hidden servers button at the foot of the rail carries the count and says it on hover. Off takes the button away too; hidden servers can still be shown again from this plugin's settings page. |
| Say so when you hide something | Switch, on by default. A short note saying what was hidden and where to find it again. |

## Permissions

- `servers.read`: reads server details
- `storage`: keeps its own data
- `ui.modify`: can change Yapfast's interface

## What differs from the original

- Yapfast already lets a plugin hide rail tiles but has no hide feature of its own (checked: no Hide Server in the rail menus, settings pages or docs), so this adds it: Hide Server and Hide Folder in the right-click menus, a Hidden servers button and a settings page to bring them back.
- Hidden servers stay in the quick switcher and its search: needs-host-API: quick switcher result filter (ui.switcher_rank only reorders). Both originals take them out of it.
- The Hidden servers button at the foot of the rail goes away when nothing is hidden or when 'Show how many are hidden' is off. With it off, bring servers back from this plugin's settings page.
- BetterDiscord's 'Only hide selected Servers while in Streamer Mode' is not ported: needs-host-API: streamer mode state (no plugin call or event tells a plugin it is on).
- BetterDiscord also clears a hidden server's mention counts and blocks opening it by link; Yapfast keeps the open server and the call's server on the rail (hiding the open one says so: it leaves the rail when you open another server), and a hidden server's unread dot is hidden with the tile (needs-host-API: none; the server stays reachable from search and links).
- The original's modal with a switch per server is a dialog and a settings page listing only what is hidden, each with Show, plus Show all (BetterDiscord's All button). Equicord's grouping by folder is a folder row per hidden folder.
- A hidden folder hides its servers with it, as the host does; they come back with it. Equicord also lists them one by one.
- Servers the account has left are kept in the list but not counted or listed.
- Everything is drawn with Yapfast's own rows, buttons and icons, so it follows the theme; the original's CSS is not used.
