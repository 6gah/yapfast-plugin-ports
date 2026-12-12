# Character Counter

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Counts the characters in the message box against Discord's limit, beside the composer's buttons or in a banner, and turns yellow and red as you near it. A port of Vencord's CharacterCounter and BetterDiscord's CharCounter.

**Port of** [CharacterCounter](https://github.com/Vendicated/Vencord/tree/main/src/plugins/characterCounter) (Vencord, by thororen, creations, GPL-3.0-or-later); [CharacterCounter](https://github.com/Equicord/Equicord/tree/main/src/plugins/characterCounter) (Equicord, by thororen, creations, GPL-3.0-or-later); [CharCounter](https://github.com/mwittrien/BetterDiscordAddons/tree/master/Plugins/CharCounter) (BetterDiscord, by DevilBro, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Message limit | 2000 (standard) / 4000 (Nitro) / My own number (default: 2000 (standard)). Discord allows 2000 characters per message, 4000 with Nitro. Yapfast can't tell which account you have. |
| Own limit | integer, default 2000. Counted against instead of Discord's. |
| Count spaces and line breaks | Switch, on by default. Discord counts them against the limit. |
| Show the counter | Beside the composer's buttons / In a banner over the chat (default: Beside the composer's buttons) |
| What it says | Count / limit (120/2000) / Characters left (1880 left) / Count alone (120) / Percent of the limit (6%) (default: Count / limit (120/2000)) |
| Only show after this much of the limit | slider, default 0. A percent of the limit; 0 shows the counter as soon as you type. |
| Show it with an empty box | Switch, off by default |
| Count the selected text too | Switch, off by default. Adds the selection's length in front (3/120/2000). Yapfast only learns the selection when you type or click the counter, so it can lag behind the mouse. |
| Colour it as you near the limit | Switch, on by default. Muted at first, then yellow, then red. |
| Turns yellow at (% of the limit) | integer, default 50 |
| Turns red at (% of the limit) | integer, default 90 |

## Permissions

- `drafts.read`: reads what you type before you send it, and the drafts you left
- `servers.read`: reads server details

## What differs from the original

- The originals draw the counter inside the message box's bottom-right corner; this draws it beside the composer's buttons (or in a banner over the chat), as Yapfast's own controls there look, because a plugin can't draw inside the box.
- Words beside the composer can't take a colour, so the yellow and red are carried by a small glyph in front of the count that shows from the warning level up (nothing but the count shows below it, as the original draws no icon); the originals colour the number itself. needs-host-API: tone on composer word buttons. Yapfast has one warning and one danger tone, so Vencord's separate yellow and orange steps are one yellow step here; where each starts is a setting.
- Vencord reads the limit from the box and the account (2000, 4000 with Nitro); Yapfast can't tell the plan, so the limit is a setting (2000, 4000 or your own number).
- Vencord counts the selected text live and hides the Nitro upsell; Yapfast learns the selection only when you type or click the counter, so counting the selection is a setting (off by default) and the upsell isn't touched.
- BetterDiscord also adds counters to nickname, custom status, notes and thread titles; Yapfast draws one for the message box only.
- Added: counting with or without spaces, four ways to say it (count/limit, characters left, count, percent), show only after a share of the limit (BetterDiscord's setting), show with an empty box, the colour levels, a page in sections, and a click on the counter that says what the count comes to.
- needs-host-API: composer.overlay (draw in the box's corner, coloured words) and a selection event (a live selection count).
