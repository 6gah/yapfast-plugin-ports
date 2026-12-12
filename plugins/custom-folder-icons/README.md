# Custom Folder Icons

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Give a server folder its own picture on your rail, for your eyes only. Right-click a folder, Change folder icon, or pick one on the plugin's page. The picture shows on the closed folder; you can also give a folder its own colour. Yapfast shows a folder's name and colour as Discord has them and can't change either; this changes only this computer. A port of Equicord's CustomFolderIcons.

**Port of** [CustomFolderIcons](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/equicordplugins/customFolderIcons) (Equicord, by sadan, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Show custom folder icons | Switch, on by default. Draw your pictures and colours on the rail. Off, every folder looks as Yapfast draws it and your choices stay saved. |

## Permissions

- `servers.read`: reads server details
- `storage`: keeps its own data
- `ui.modify`: can change Yapfast's interface

## What differs from the original

- Checked, not built in: Yapfast shows a folder's name and colour as Discord has them and can't change either (renaming and recolouring folders is listed as Later; the server-list-undo port adds a folder settings dialog), and a closed folder shows its servers' icons; there is no picture for a folder. This adds a local picture and a local colour that only this computer sees.
- The picture must be on Discord's CDN (cdn.discordapp.com or media.discordapp.net), as the host's rail loads only those; a local file or any other address is not kept, and Save says so. The original takes any png address.
- The picture shows on the closed folder in place of the 2x2 server icons. Yapfast's ui.mark_place draws it in its own tile, so the original's background tint behind the picture and its 'Use a solid background' switch are not ported: needs-host-API: ui.mark_place folder icon background / opacity.
- The original's size slider (25 to 200 percent) is not ported: needs-host-API: ui.mark_place folder icon scale. The tile fits the picture as Yapfast draws it.
- The open folder keeps Yapfast's own folder icon; a second tab, Colour, sets the folder's colour on this computer: its background while closed, its icon and strip while open (a user-chosen colour, so the one hard-coded colour). A different picture for the open state is not possible: needs-host-API: ui.mark_place folder icon for the open state.
- Yapfast's folder menu has no submenus, so the original's one Change Icon row is two: Change Folder Icon (a window with Closed and Open tabs and Save/Unset) and Reset Folder Icon. The original needed a hover to refresh; the rail updates at once.
- Added: a settings page listing Changed Folders (Edit, Remove), a picker of your folders by name (an unnamed folder is named by its servers, as Discord does), Reset all with a confirmation, and a Show custom folder icons switch. Only folders Discord gives an id can be changed.

## Notes

- A folder the account no longer has keeps its saved choice but nothing is drawn for it.
