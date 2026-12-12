# Better Activities

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

What people are doing as a bare green icon beside their name in the member list (a gamepad for playing, music for Spotify, a globe for streaming, an eye for watching…), each kind on or off (playing and listening start off, since Yapfast already draws those), people and activities left out by pick. Yapfast already shows each member's activity icon and name under their name, and every activity on their profile, so this adds only the per-kind mark and the filters. A port of Equicord's BetterActivities and BetterDiscord's ActivityIcons.

**Port of** [BetterActivities](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/betterActivities) (Equicord, by D3SOX, Arjix, AutumnVN, thororen, GPL-3.0-or-later); [ActivityIcons](https://github.com/Neodymium7/BetterDiscordStuff/tree/main/ActivityIcons) (BetterDiscord, by Neodymium, MIT). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Member list | Switch, on by default. Show activity icons in the member list |
| Names | Switch, off by default. Show the activity's name beside its icon, within the member list's 16 characters |
| Special first | Switch, on by default. Show special activities first (Currently Spotify and Twitch) |
| Ignore bots | Switch, on by default. Show no icons for bots |
| Normal activity icons | Switch, on by default. Show icons for normal activities (games and other activities). |
| Listening icons | Switch, on by default. Show icons for listening activities (Spotify). |
| Other listening icons | Switch, on by default. Show icons for listening activities other than Spotify. |
| Streaming icons | Switch, on by default. Show icons for streaming activities (Twitch, YouTube). |
| Watching icons | Switch, on by default. Show icons for watching activities (YouTube Watch Together, etc.). |
| Competing icons | Switch, on by default. Show icons for competing activities. |
| Hang out icons | Switch, on by default. Show icons for hanging out. |

## Permissions

- `people.read`: reads people's profiles
- `storage`: keeps its own data

## What differs from the original

- Yapfast already shows what people are doing: each member's activity icon (a controller, a music note or a screen), its name and '+N' for more under their name in the member list; a card of their first activity on the profile card, with the next peeking behind it; and every activity, with picture, details and time, in the Activity tab of the full profile (people.rs status_line, members.rs, profile/body.rs activity_tiles, profile/full.rs activity tab). So this port draws no profile section, carousel, list or dialog of activities, and has no User popout, All activities style, Pictures or Render GIFs settings; it adds only the per-kind mark beside the name and the filters.
- The member list's mark is a bare green Yapfast icon for the kind of activity (a gamepad, music, headphones, a globe for streaming, an eye for watching, a crown, a speech bubble) rather than the game's or app's own picture: a member list badge is a few characters, and those pictures are on Discord's servers, which a plugin can't show. It sits beside the name, next to Yapfast's own name and '+N' under it, and tells apart Spotify, other listening, streaming, watching, competing and hanging out, which Yapfast's three icons don't.
- The member list tells plugins one line per person, their custom status or else what they're doing, so a person with a custom status shows no mark and only their first activity is marked there.
- The icon size and removing Yapfast's own activity line aren't offered: the list's badge text and Yapfast's line aren't a plugin's to change. ActivityIcons' Rich Presence Icons and Platform Icons aren't either: the member list tells a plugin only the activity's line, not its pictures or platform. Equicord's Hide Tooltip has no counterpart (it hides Discord's activity lists in places Yapfast doesn't draw).
- Yapfast already draws its own green icon for playing, Spotify and other listening in the line under the name, so with these icons on (as in the original) a person shows two marks for them; the per-kind switches turn the beside-the-name one off.
- Added: each kind of activity (playing, Spotify, other listening, streaming, watching, competing, hanging out) on or off as ActivityIcons offers, the activity's name beside its mark, bots left out, people left out (picked from friends and the member list, or from their menu) and activities left out (picked from those seen).
- Removed from the first port: the profile section (carousel or list, pictures, Render GIFs) and the 'All activities' menu dialog, which drew a second copy of what Yapfast's profile already shows.
