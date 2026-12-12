# Spotify Crack

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Free listen along, no auto-pausing in voice chat, and allows activity to continue playing when idling

**Port of** [SpotifyCrack](https://github.com/Vendicated/Vencord/tree/ff5810de5ac334c912321d7528d6d923d28c2db5/src/plugins/spotifyCrack) (Vencord, by Cyn, Nuckyz, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Disable Spotify auto-pause | Switch, on by default |
| Keep Spotify activity playing when idling | Switch, off by default |

## Permissions

- `spotify.overrides`: can skip Discord's Spotify Premium check for Listen Along, stop Discord pausing Spotify while you talk, and keep your song shown while you're idle

## What differs from the original

- Free listen along is always on, as in the original, whose Premium patch has no switch: Discord's Premium check before a Listen Along (the profile's product from Spotify) passes. The play then goes to Spotify's Web API as Discord sends it, and Spotify decides; a free account's refused play shows nothing more, as in Discord.
- Applies at once; the original needs a restart for both switches.
