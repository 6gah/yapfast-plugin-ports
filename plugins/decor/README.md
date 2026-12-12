# Decor

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Shows the custom avatar decorations people set with Decor, the free decoration library shared among its users, on their profiles. A port of Vencord's Decor.

**Port of** [Decor](https://github.com/Vendicated/Vencord/tree/main/src/plugins/decor) (Vencord, by FieryFlames, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Animated decorations | Switch, on by default |
| Show yours too | Switch, on by default |
| Hours before a person is looked up again | integer, default 6 |

## Permissions

- `people.read`: reads people's profiles
- `network`: connects to the sites it lists, and can have Discord open links to them as you
- `storage`: keeps its own data
- hosts: `decor.fieryflames.dev`

## What differs from the original

- Shows decorations only. Choosing or uploading your own needs Decor's sign-in through Discord OAuth, which a plugin can't do; set yours in a client that has Decor and it shows here.

## Notes

- Yapfast draws a plugin's identity answers on the profile card only, so far; the author line, member list and DMs still show Discord's own.
- A decoration found after the card opened is drawn at once.
