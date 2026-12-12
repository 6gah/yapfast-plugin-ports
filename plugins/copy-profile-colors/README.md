# Copy Profile Colors

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

A row in a person's menu that copies their profile's two theme colours, the gradient Nitro gives a profile, and in a server one more for their server profile's. Copy them as the original's line, hex, RGB, HSL, a CSS gradient, Discord's numbers or JSON, or pick one from a window that shows every form. A profile without a theme can give its banner colour instead. A port of Equicord's CopyProfileColors.

**Port of** [CopyProfileColors](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/copyProfileColors) (Equicord, by Crxa, Cortex, Gir0fa, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Copy them as | Equicord's form / Hex: #101111, #653066 / Hex, one per line / RGB: rgb(16, 17, 17), … / HSL: hsl(180, 3%, 6%), … / A CSS gradient / Discord's numbers: 1052945, … / JSON: ["#101111", "#653066"] / Show every form to pick from (default: Equicord's form). Equicord's form is Primary-color #…, Secondary-Color #…, as the original copies them. |
| Write hex in capitals | Switch, off by default |
| Copy the banner colour when there's no theme | Switch, on by default. A profile without Nitro's theme colours often has one banner colour. Off, it says there are none, as the original does. |
| Say what was copied | Switch, on by default |

## Permissions

- `clipboard.write`: copy text to your clipboard when you click something in it
- `people.read`: reads people's profiles
- `servers.read`: reads server details

## What differs from the original

- Equicord shows Copy Server Profile Colors only when the server profile has colours of its own; a Yapfast menu row can't be shown on that, so it shows in every server, and copies the main profile's colours when the server profile has none.
- Yapfast reads the profile when the row is chosen, so the copy comes a moment later; if that is too long after the click to write the clipboard, a small window with Copy appears instead.
- Added: hex, hex per line, RGB, HSL, a CSS gradient, Discord's numbers, JSON, or a window with every form; capitals for hex; the banner colour for a profile without a theme; a toast with what was copied.
