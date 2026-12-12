# View Icons

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

View avatar, View server avatar and View banner rows on a person's menu and View icon on a server's: each opens the picture in a window, with a button for the full-size file and one to copy its link. Choose the file format and size, whether a row opens a window, the browser or just copies the link, and whether a banner's colour shows with it. A port of Vencord's and Equicord's ViewIcons and BetterDiscord's ViewProfilePicture.

**Port of** [ViewIcons](https://github.com/Vendicated/Vencord/tree/main/src/plugins/viewIcons) (Vencord, by Ven, TheKodeToad, Nuckyz, nyx, GPL-3.0-or-later); [ViewIcons](https://github.com/Equicord/Equicord/tree/main/src/plugins/viewIcons) (Equicord, by Ven, TheKodeToad, Nuckyz, nyx, GPL-3.0-or-later); [ViewProfilePicture](https://github.com/Skamt/BDAddons/tree/main/ViewProfilePicture) (BetterDiscord, by Skamt, see the original). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Picture format | WebP / PNG / JPG (default: WebP). The file type of a picture that doesn't move. Discord can give any of the three. |
| Animated picture format | WebP / GIF (default: WebP). The file type of a picture that moves. The original always gives WebP. |
| Open at full size | Switch, on by default. Open and copy the biggest picture Discord has (4096 px) in place of the size above. The original's window shows the chosen size and its link opens the biggest. |
| Picture size | 16 / 32 / 64 / 128 / 256 / 512 / 1024 / 2048 / 4096 (default: 1024). How many pixels wide the link a row opens or copies is. Used while Open at full size is off. |
| A row opens | A window with the picture / The picture in your browser / Nothing, it copies the link (default: A window with the picture). What choosing a row does. If Yapfast can't open the browser or copy in time, the window shows instead. |
| Show the file's details | Switch, on by default. Under the picture in the window: its type and size. |
| Say what happened | Switch, on by default. A short note when a link is copied or a picture isn't there. |
| View avatar | Switch, on by default. A row on a person's menu. |
| View server avatar | Switch, on by default. A row on a person's menu in a server. It says so when they have no server avatar. |
| View banner | Switch, on by default. A row on a person's menu. |
| View icon | Switch, on by default. A row on a server's menu. |
| Show the banner's colour | Never / No banner picture / Always (default: No banner picture). ViewProfilePicture's Include banner color: the colour of a profile's banner beside it. |

## Permissions

- `people.read`: reads people's profiles
- `servers.read`: reads server details
- `clipboard.write`: copy text to your clipboard when you click something in it
- `open.app`: opens other apps

## What differs from the original

- The originals make the avatar, banner and icon pictures themselves clickable and ViewProfilePicture adds a button on the profile; Yapfast's profile and server icons can't take a plugin's click, so each is a row on the person's or server's menu instead (View Avatar, View Banner, View Icon).
- The window shows the picture at 512 px a side (a banner at 512 x 205), the most a picture cell takes, in the format you chose; the originals' viewer shows the chosen size itself, which can be up to 4096 px. Its Open full size button opens the file at the chosen format and size through Yapfast's leaving-link window.
- View Server Avatar compares the server's picture of a person with their main avatar and says so when they match; it relies on people.member giving the server avatar, which isn't confirmed.
- needs-host-API: banner and splash of a server (servers.list gives only the icon), so Vencord's View Banner on a server has no row.
- needs-host-API: a group DM's icon (rooms.get has no icon), so Vencord's View Icon on a group DM has no row.
- needs-host-API: a person's avatar decoration address (people.get has none), so View Avatar Decoration has no row.
- Not possible: clicking the pictures in a DM's header, its start-of-conversation avatar or the profile popout; ViewProfilePicture's button on hover and its carousel (the window shows one picture, banner and its colour together).
- Added: WebP, PNG or JPG for still pictures and WebP or GIF for moving ones, any size from 16 to 4096 px, a row that opens the browser or only copies the link, a Copy link button, a Copy colour button, and a switch for each row.
