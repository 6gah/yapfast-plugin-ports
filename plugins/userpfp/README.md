# UserPFP

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Custom avatars for people, from the shared UserPFP database and from a list of your own, shown on their profile card, the one place Yapfast draws a plugin's avatar today. A port of Equicord's UserPFP.

**Port of** [UserPFP](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/userpfp) (Equicord, by Nexpid, thororen, soap phia, sketchmyname, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Use the shared UserPFP database | Switch, on by default. Downloads its list (about half a megabyte) from userpfp.github.io now and then. |
| Database address | string, default https://userpfp.github.io/UserPFP/source/data.json. Where the avatar list is read from. |
| Hours before the database is fetched again | integer, default 24 |
| Show your own database avatar too | Switch, on by default |
| Avatars of your own (old) | A list: User ID, PNG/GIF URL. Moved to Avatars of your own on the plugin's page. |

## Permissions

- `people.read`: reads people's profiles
- `network`: connects to the sites it lists, and can have Discord open links to them as you
- `storage`: keeps its own data
- `open.app`: opens other apps
- hosts: `userpfp.github.io`

## What differs from the original

- Set Avatar in a person’s menu opens the original’s Custom Avatar window with its URL field; dragging or uploading a file isn’t there, since a plugin window can’t take a file, and the Local preview shows only pictures on Discord’s CDN until saved. Your avatars are listed on the plugin's page, each person by name with their avatar: pick someone there to open the same window, Remove takes theirs away (the old typed User ID list moved into it once). Local to you, as in the original.
- The original can prefer Discord’s own animated (Nitro) avatar over the database one. A plugin isn’t told whether someone has an animated avatar, so the database and your list always win.
- The database is fetched by this plugin at most once every hours you choose and kept on this computer, the avatar addresses themselves are fetched by Yapfast as it draws a person.
- Yapfast draws a plugin’s avatar for a person on their profile card today, and not yet on message rows or the member list; this port answers for every place a person is drawn, so more of them show it as Yapfast wires them.
- The original's Override Server Avatars isn't there: a plugin isn't told whether someone has a server avatar, so your avatar and the database's are used in servers too (the original's default).
- Added Database address (UserPFP's URL to load database from).

## Notes

- Picture addresses come from the UserPFP database (raw.githubusercontent.com) or your own list; anyone who can change the database can change what the avatar is.
