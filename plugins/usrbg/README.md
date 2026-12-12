# USRBG

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Shows the free custom profile banners people set through USRBG. Each person is looked up once and remembered for a day. A port of Vencord's USRBG.

**Port of** [USRBG](https://github.com/Vendicated/Vencord/tree/main/src/plugins/usrbg) (Vencord, by AutumnVN, katlyn, pylix, TheKodeToad, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Show yours too | Switch, on by default |
| Hours before a person is looked up again | integer, default 24 |

## Permissions

- `people.read`: reads people's profiles
- `network`: connects to the sites it lists, and can have Discord open links to them as you
- `storage`: keeps its own data
- hosts: `usrbg.is-hardly.online`

## What differs from the original

- Vencord downloads USRBG's whole list (6 MB, 212,000 people); a Yapfast plugin's answer carries at most 752 KiB, so each person is checked with a HEAD request when first shown and remembered for a day.
- No Nitro-banner preference: Yapfast doesn't tell a plugin whether someone has a banner of their own.
- No voice chat backgrounds (the original's Voice Background): Yapfast has no plugin surface on voice tiles.

## Notes

- Yapfast draws a plugin's identity answers on the profile card only, so far; the author line, member list and DMs still show Discord's own.
- A banner found after the card opened is drawn at once: the plugin asks Yapfast to look again.
