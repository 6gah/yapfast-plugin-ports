# Image Filename

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Shows the file name (and optionally the size) of the pictures and GIFs attached to a message, as a line under it. A port of Vencord's ImageFilename.

**Port of** [ImageFilename](https://github.com/Vendicated/Vencord/tree/main/src/plugins/imageFilename) (Vencord, by Ven, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Show full URL | Switch, off by default. Show the full URL of the image instead of just the file name. Always enabled for GIFs because they usually have no meaningful file name |
| Name other files too | Switch, off by default. Off: only pictures, GIFs and videos. |
| Show sizes | Switch, off by default |
| Only when a message has at least this many | integer, default 1 |

## Permissions

- `messages.read`: reads your messages
- `servers.read`: reads server details

## What differs from the original

- A plugin can't add a tooltip to a picture, so the names are a line under the message, always shown, instead of on hover.
- It names files attached to messages. Pictures from links and embeds have no attachment name.
- Added: name other files, show sizes, and a minimum count.
