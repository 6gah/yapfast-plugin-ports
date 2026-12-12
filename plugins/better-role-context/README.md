# Better Role Context

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Right-click a role on someone's profile to copy its colour, its ID or its mention, view its icon, or see its details: colour, position, permissions and who in the open member list has it, or edit it in the server's settings. A port of Vencord's BetterRoleContext.

**Port of** [BetterRoleContext](https://github.com/Vendicated/Vencord/tree/main/src/plugins/betterRoleContext) (Vencord, by Ven, goodbee, Nightmare, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Role Icon File Format | png / webp / jpg (default: png). File format to use when viewing role icons |
| Copy a colour as | #5865f2 / 5865f2 / rgb(88, 101, 242) / 5793266 (a number) (default: #5865f2) |
| Size of a role icon opened in the browser | As uploaded / 64 px / 128 px / 256 px / 512 px (default: As uploaded) |
| Say when something is copied | Switch, on by default |

## Permissions

- `servers.read`: reads server details
- `people.read`: reads people's profiles
- `clipboard.write`: copy text to your clipboard when you click something in it
- `open.app`: opens other apps

## What differs from the original

- Edit Role is in the menu and the details dialog: it opens the role in the server's settings. When Yapfast has read the server's permissions and they lack Manage Roles, it says so instead.
- View Role Icon shows the icon at 128 px in a dialog, as the original's image modal, with Open in Browser under it (at the size you choose, after Yapfast's leaving question).
- View Role Members is a dialog in place of Discord's role member popout: the people in the open member list who have the role, with their avatars and count, a click opening their profile. In a large server that is the part of the list Discord has sent, as the original's popout was.
- The rows are on a role's right-click menu on a profile, where Yapfast puts them; the member list's role headers have no menu yet. Developer Mode isn't needed.
- Added after the original's rows: Copy Role Mention and Role Details (the role's colour, position, permissions, whether it is mentionable or managed); copy a colour as #rrggbb, rrggbb, rgb() or a number; open icons at a size; the role is found in whichever of your servers has it.
