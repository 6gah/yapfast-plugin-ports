# Platform Indicators

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Shows where someone is signed in, with a small badge for each of Desktop, Mobile, Web and Console, in the member list, beside the name on their messages and on the friends page. Coloured by their status there. A port of Vencord's and Equicord's PlatformIndicators and BetterDiscord's PlatformIndicators.

**Port of** [PlatformIndicators](https://github.com/Vendicated/Vencord/tree/ff5810de5ac334c912321d7528d6d923d28c2db5/src/plugins/platformIndicators) (Vencord, by kemo, TheSun, Nuckyz, Ven, GPL-3.0-or-later); [PlatformIndicators](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/plugins/platformIndicators) (Equicord, by kemo, TheSun, Nuckyz, Ven, neoarz, GPL-3.0-or-later); [APlatformIndicators](https://github.com/Strencher/BetterDiscordStuff/blob/d5a97612fc37abaf25b8358458d1c378748e8e54/PlatformIndicators/APlatformIndicators.plugin.js) (BetterDiscord, by Strencher, see the original). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Where to show it | heading |
| In the member list | Switch, on by default. One badge after the name, with every platform they are on. |
| Beside the name in messages | Switch, on by default. One badge per platform on the author line. |
| On the friends page | Switch, on by default. Badges after each friend's name, in every tab. |
| Show on bots | Switch, off by default. Bots are usually on the web, so it adds little. |
| Which platforms | heading |
| Desktop | Switch, on by default |
| Mobile | Switch, on by default |
| Web | Switch, on by default |
| Console or game | Switch, on by default. Someone playing on a console or in a game, which Discord calls embedded. |
| How it looks | heading |
| Badge | Icon and words / Words / Icon where there is one (default: Icon and words). Yapfast has no desktop or phone icon, so Icon uses its globe for Web and its gamepad for Console, and words for the rest. |
| Badge face | Tinted / Solid / Plain (default: Tinted) |
| Colour by status | Switch, on by default. Green for online, yellow for idle, red for do not disturb, as the original's icons are. Off makes them all the same tone. |
| Do not disturb colour | string, default #f23f43. A hex colour such as #f23f43: Discord's red, which the original's do not disturb icons have. Empty takes the theme's accent. |
| Follow the theme for do not disturb | Switch, off by default. Do not disturb's badges take the theme's accent and ignore the colour above. |

## Permissions

- `people.read`: reads people's profiles
- `ui.modify`: can change Yapfast's interface

## What differs from the original

- PARTLY BUILT IN: Yapfast already puts a phone marker on the status dot of someone who is online only on a phone. This adds what it lacks: a badge for Desktop, Mobile, Web and Console, in the member list, on the author line and on the friends page, with a switch for each.
- Yapfast has no desktop, phone or monitor icon, so a badge is words (Desktop, Mobile) with the globe for Web and the gamepad for Console where the badge style says icons. Colour follows the status as the original's icons do (online green, idle yellow, do not disturb in Discord's red #f23f43, a colour setting you can change; 'Follow the theme for do not disturb' takes the theme's accent instead). The badges are Yapfast's own badge faces (Tinted, Solid or Plain), not Discord's SVG icons.
- The member list takes one badge per person from a plugin, so everything someone is on is one badge (PC Mob for desktop and mobile, in the best status they have there); the author line takes one badge per platform, up to three. VR and the original's console icon choices (Equicord, Suncord, Vencord) are not there: Discord only says desktop, mobile, web or embedded.
- Not drawn: Discord's DM list, the profile card's name row, avatars (BetterDiscord's Show on Avatars, in Discord Badges, Favorites) and the per-surface icon table; a DM row has no person Yapfast tells plugins about, and a plugin cannot draw on avatars or the profile name row. A friend's platforms are on the friends page instead.
- Where someone is signed in comes from the presences Discord already sent Yapfast, so the badge appears a moment after the row; someone offline, or whose presence hasn't arrived, shows nothing. A presence change asks again at most once every 5 seconds per person; a person's answer is trusted for 2 minutes, since a change of client alone sends no event. At most 2000 people are remembered. Your own sessions are not read from the account's session list, so you show only if Discord sends your presence back.
