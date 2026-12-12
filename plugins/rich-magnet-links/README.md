# Rich Magnet Links

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Shows each magnet link in a message as the file's name in place of the long link (on your screen only; copying or replying takes the real text), with its size, hash and trackers in a card under the message with Copy and Open in your torrent app. Opening one hands it to the app your system opens magnet links with, after Yapfast asks. A port of Equicord's RichMagnetLinks.

**Port of** [RichMagnetLinks](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/richMagnetLinks) (Equicord, by cassie, mochienya, secp192k1, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Show each magnet link | A card with buttons / One line under it / Only highlight its text (default: A card with buttons). In a card under the message with buttons, as one line under the text, or only by highlighting its text. |
| Show the file's name in place of the link | Switch, on by default. As the original's pill does. Only on your screen: copying or replying takes the real link. A link over 500 characters keeps its words. |
| Highlight a link's text, with the file's name on hover | Switch, off by default. For a link that stays as text, such as one over 500 characters. |
| Show the info hash | Switch, off by default |
| List the trackers | Switch, off by default. Off, the card says how many there are. |
| An Open button | Switch, on by default. Hands the link to the app your system opens magnet links with, after Yapfast asks. |
| A Copy button | Switch, off by default |
| Most magnet links shown under one message | integer, default 4 |
| In your own messages too | Switch, on by default |

## Permissions

- `messages.read`: reads your messages
- `messages.filter`: can hide messages from you
- `open.app`: opens other apps
- `clipboard.write`: copy text to your clipboard when you click something in it

## What differs from the original

- The link is shown as the file's name in bold, as the original's pill shows the name, through a decoration's replace: on your screen only, and copying, replying or editing take the real link. The pill's magnet icon and its click are not possible in replaced text (replaced words are markdown, and a magnet address is not an autolink), so the card under the message carries the Open in torrent app button; Open asks first, as every link Yapfast opens does.
- A link over 500 characters can't be found by replace, so it keeps its own words: they are highlighted with the name on hover when that setting is on, and a link written in <angle brackets> gets the summary as a tooltip.
- A link written inside `code` is never replaced (the bold marks would show), and a replaced link's name carries the highlight and the summary on hover when the highlight is on or Show is Mark only.
- Show the file's name in place of the link (on by default) can be turned off to leave the link's words as sent.
- The card under the message carries the size, trackers, web seeds, hash and Copy / Open buttons; with the name replaced into the text it no longer repeats the name as a title (a link that stays as text keeps its card title). One line under the message and only the highlight are other ways to show it.
- Needs messages.filter as well as messages.read, since replace changes what a message says on your screen.
