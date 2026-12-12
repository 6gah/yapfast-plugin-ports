# Talk In Reverse

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

A composer switch that sends what you write backwards, by letter or by word, leaving code and links as written if you like. A port of Equicord's TalkInReverse.

**Port of** [TalkInReverse](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/talkInReverse) (Equicord, by Tolgchu, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Mode | Every letter / The order of the words / Each word on its own (default: Every letter). What gets reversed |
| Keep Code And Links | Switch, off by default. Leave code, links and mentions as written |
| Show Icon | Switch, on by default. Show a button in the chat bar to toggle reversing |

## Keybinds

- Turn sending backwards on or off (Settings → Keybinds)

## Permissions

- `messages.intercept`: can change what you send
- `keybinds`: offers actions you can bind to keys; it never sees your keys

## What differs from the original

- Added: reversing the order of the words or each word alone as well as every letter, leaving code, links and mentions as written, a keybind, and a toast when the switch changes while the chat bar button is hidden.
- The chat bar button turns green when on as a wash behind its icon (a swap-arrows glyph), not a green glyph.
