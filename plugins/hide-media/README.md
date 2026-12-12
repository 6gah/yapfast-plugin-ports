# Hide Media

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

A button on a message's hover bar that hides that message's pictures, videos, files and stickers, and shows them again. Hidden messages stay hidden after a restart. A port of Vencord's HideMedia.

**Port of** [HideMedia](https://github.com/Vendicated/Vencord/tree/main/src/plugins/hideAttachments) (Vencord, by Ven, c0nnorgg, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Show the hover bar button | Switch, on by default |
| Leave a Media Hidden line where the media was, with Show Media | Switch, on by default |
| Messages remembered | integer, default 2000 |

## Commands

- `/unhide-media`: Show the media of every message hidden by Hide Media

## Permissions

- `messages.filter`: can hide messages from you
- `storage`: keeps its own data

## What differs from the original

- The hover bar button is Yapfast's image icon with the words Hide Media / Show Media as its tooltip, one button for hide and show, not the original's crossed-out image; it can't be shown only on messages that carry media, because the bar draws the same button for every message.
- Hidden messages are remembered by their id, up to a number you choose, oldest forgotten first; Vencord keeps every id.
- The Media Hidden line can be turned off, and has a Show Media link.
