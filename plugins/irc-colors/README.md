# IRC Colors

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Gives every person their own name colour, worked out from their ID, as in IRC clients: in messages, mentions, the member list and the voice list. Choose how light and vivid the colours are, shuffle them with a seed, and keep people's role colours if you like. A port of Vencord's IrcColors.

**Port of** [IrcColors](https://github.com/Vendicated/Vencord/tree/main/src/plugins/ircColors) (Vencord, by Grzesiek11, jamesbt365, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Lightness | slider, default 70. Lightness, in %. Change if the colors are too light or too dark |
| Saturation | slider, default 100. Saturation, in %. Change if the colors are too vibrant or dull |
| Seed | string. Changing this will shuffle everyone's username color to a new color |
| Apply color only to users without color | Switch, off by default. Apply colors only to users who don't have a predefined color. Yapfast knows role colors in the conversation that is open. |
| Apply color only in DMs | Switch, off by default. Apply colors only in direct messages; do not apply colors in servers. |
| Color yourself too | Switch, on by default. Off, your own name keeps its color. |

## Permissions

- `people.read`: reads people's profiles

## What differs from the original

- Yapfast's identity answers colour a name wherever it shows a person (messages, mentions, the member list, the voice list), and a plugin isn't told where a name is drawn, so the original's Member list colors switch (leave the member list's role colours alone) isn't offered.
- Apply color only to users without color can tell for the conversation that is open, since Yapfast reads role colours only there; elsewhere everyone gets one.
- Added: a switch to leave your own name alone. The settings are grouped under Colors and Who gets one.
