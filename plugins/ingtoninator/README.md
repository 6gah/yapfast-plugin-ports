# Ingtoninator

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Adds -ington to a random word of each message you send, with a composer switch to turn it on and off. A port of Equicord's Ingtoninator.

**Port of** [Ingtoninator](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/ingtoninator) (Equicord, by zyqunix, BioTomateDE, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Show Icon | Switch, on by default. Show a button to toggle the Ingtoninator plugin |
| Is Enabled | Switch, on by default. Enable or disable the Ingtoninator |
| Start Enabled | Switch, on by default. Moved to Is Enabled. |
| Suffix | string, default ington. The ending added to the word |
| Words | integer, default 1. How many words of each message get the suffix |
| Skip Code | Switch, on by default. Leave words in code blocks and inline code alone |

## Permissions

- `messages.intercept`: can change what you send
- `storage`: keeps its own data

## What differs from the original

- Added: how many words to change, the ending itself, and leaving code alone.
- The word is picked from a clock reading and the message, so the same message can come out differently each time.
- As the original's isEnabled, Is Enabled is the switch the chat bar button flips; the button turns red when off, but it is a star (Yapfast has no leaf to draw) on a red wash rather than a red glyph. The state the button used to keep apart, and the old Start Enabled, move into Is Enabled once.
