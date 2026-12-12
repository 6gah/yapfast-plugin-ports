# Guild Picker Dumper

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

A server's menu downloads its emoji, its stickers or both: as zip files or one file each, named as you choose, with a list of names and links if you like. Yapfast saves at most 768 KB a file and opens each save dialog on a click of yours, so a big server comes in several zip parts, a click each. A port of Equicord's GuildPickerDumper.

**Port of** [GuildPickerDumper](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/guildPickerDumper) (Equicord, by Cortex, Samwich, Synth, thororen, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Save them as | Zip files (as few as fit) / One file each (default: Zip files (as few as fit)) |
| File names | name_id.png / name.png / id.png (default: name_id.png) |
| Emoji and stickers in folders of their own in a zip | Switch, on by default |
| Emoji size | As uploaded / 512 px / 256 px / 128 px / 64 px / 48 px (default: 512 px) |
| Animated PNG stickers end in | .apng / .png (default: .apng) |
| Include Lottie stickers (.json animations) | Switch, on by default |
| Include emoji the server can't use now | Switch, on by default. Emoji past the server's boost slots. |
| Add a list of names, IDs and links (JSON) | Switch, off by default |
| Largest zip part in KB | integer, default 740. One save carries at most about 740 KB once Yapfast encodes it for the trip. |

## Permissions

- `servers.read`: reads server details
- `media.read`: reads attachments and pictures
- `files.save`: saves files where you choose

## What differs from the original

- A big server comes in several zip files, a click each: Yapfast saves at most 768 KB in one file (about 740 KB once encoded for the trip) and opens each save dialog behind a click of yours, so the dialog has a Save button for each part. The original saves one zip of any size at once. The files are stored in the zip, not compressed, as PNG and GIF hardly compress.
- The plugin reads ahead at most two parts while it waits for your clicks, so a large server doesn't fill memory.
- Added: emoji and stickers together, one file each instead of zips, file names (name_id, name or id), folders in the zip, emoji size, .apng or .png for animated stickers, Lottie stickers and unusable emoji left in or out, and a JSON list of names, IDs and links.
- Files are read through Yapfast (`media.get`, Discord's files through Yapfast's own session); a file that can't be read is named in the dialog and left out.
