# Save Favorite GIFs

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Saves your favourite GIFs to a file you choose: every one, or only the ones that still load, as a text list, JSON, CSV, Markdown or an HTML page to look through. /savegifs and /saveworkinggifs, or the buttons on its settings page. A port of Equicord's SaveFavoriteGIFs.

**Port of** [SaveFavoriteGIFs](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/saveFavoriteGIFs) (Equicord, by thororen, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| File format | Text (.txt) / JSON (.json) / CSV (.csv) / Markdown (.md) / Web page (.html) (default: Text (.txt)). Text has one link per line, JSON carries sizes, CSV is for a spreadsheet, Markdown is links, and the web page shows them. |
| Which address | The link / The file / Both (default: The link). A favourite has the link Discord keeps it by (a Tenor page, say) and the file it plays. JSON, CSV and the page always carry both. |
| Put the date in the file name | Switch, on by default |
| Check GIFs kept on Discord too | Switch, on by default. For the working check: Discord's own files are read through Yapfast, which downloads each one (up to about 750 KB) to see that it is there. |
| Keep GIFs that can't be checked | Switch, on by default. For the working check: a GIF on a site this plugin doesn't reach (it reaches Tenor, Giphy and Imgur) is kept in the file unless this is off. |
| Show progress toasts | Switch, on by default |

## Commands

- `/savegifs`: Save all favorite GIF urls to a text file
- `/saveworkinggifs`: Test all favorite GIFs and only save the ones that are still working

## Permissions

- `media.read`: reads attachments and pictures
- `files.save`: saves files where you choose
- `network`: connects to the sites it lists, and can have Discord open links to them as you
- hosts: `*.tenor.com`, `*.giphy.com`, `*.imgur.com`

## What differs from the original

- The file goes where you choose in the save dialog, with the name filled in.
- Added: JSON, CSV, Markdown and an HTML page as well as plain text, which address goes in (the link Discord keeps or the file itself), and the date in the name as a choice.
- The working check reaches Tenor, Giphy and Imgur, which the manifest lists, and Discord's own files through Yapfast (each downloaded, up to about 750 KB, to see it is there); a GIF on any other site can't be checked and is kept or left out as you choose. The original asks every site.
- The buttons are on the plugin's settings page; Equicord's Toolbox has no counterpart here, so its setting isn't either.
- When a check takes longer than a few seconds, the file waits for a click on a toast before the save dialog opens, since Yapfast opens one only behind a click of yours. A list too long for one file (over 760 KB) is saved in numbered parts, a click each.
