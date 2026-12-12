# Keyboard Sounds

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Adds OperaGX or osu! sound effects when typing on your keyboard. Heads up: it hears every key you press while Yapfast is in front, and when it starts it downloads its sounds from GitHub (raw.githubusercontent.com, Equicord's Equibored repository), as the original does. A port of Equicord's KeyboardSounds.

**Port of** [KeyboardSounds](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/keyboardSounds) (Equicord, by HypedDomi, Etorix, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Volume | slider, default 100. Volume of the keyboard sounds. |
| Sound Pack | OperaGX / osu! (default: OperaGX). Sound pack to use. |

## Permissions

- `keys.read`: sees which keys you press anywhere in Yapfast (not what you type into other apps)
- `audio.play`: plays sounds and speech
- `network`: connects to the sites it lists, and can have Discord open links to them as you
- hosts: `raw.githubusercontent.com`

## What differs from the original

- Yapfast doesn't tell a plugin when a sound has finished playing, so the random pick doesn't lean away from a sound that is still playing (the original keeps three copies of each sound and prefers one that isn't). Sounds still overlap, as the original's copies do.

## Notes

- Downloads its sounds from raw.githubusercontent.com (Equicord's Equibored repository) when it starts, as the original does; the network permission is for that host only. The OperaGX and osu! recordings are not bundled.
- Hears every key you press while a Yapfast window is in front (the keys.read permission), as the original's listener on the whole page does, to know which sound to play; keys pressed in other apps never reach it, it is never told the characters you type, and it keeps none of it.
