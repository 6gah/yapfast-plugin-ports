# Show Timeout Duration

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Shows how much longer someone's timeout lasts: a badge after their name on their messages that counts down (or keeps the time in its tooltip), when it ends beside them in the member list, and a line on their profile. Read from the open conversation's member list. A port of Vencord's ShowTimeoutDuration.

**Port of** [ShowTimeoutDuration](https://github.com/Vendicated/Vencord/tree/main/src/plugins/showTimeoutDuration) (Vencord, by Ven, Sqaaakoi, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| On their messages | Switch, on by default. A badge after the name of a timed-out member. |
| Display Style | In the Tooltip / On the badge (default: On the badge). How to display the timeout duration |
| Time written as | 2h 13m timeout remaining / 2 hours 13 minutes left / until 14:05 (default: 2h 13m timeout remaining) |
| In the member list | Switch, on by default. When the timeout ends, beside their name. |
| On profiles | Switch, on by default. A line on the profile of a timed-out member: how long is left and when it ends. |
| Badge colour | Red / Yellow / Accent / Muted (default: Red) |
| Red badge colour | string, default #ed4245. The chip's colour for Red: a hex such as #ed4245, Discord's danger red as the original shows it. Empty takes the theme's accent. Yellow, Accent and Muted are the theme's own colours. |
| Red badge words | string, default #ffffff. The words' colour on the red chip, a hex such as #ffffff. |
| Count down every | Minute / 30 seconds / 15 seconds (default: Minute). Each time, the messages on screen are drawn again while anyone in the list is timed out. |

## Permissions

- `people.read`: reads people's profiles
- `servers.read`: reads server details

## What differs from the original

- The original puts the countdown beside Discord's timeout icon on a message, or in that icon's tooltip. A plugin can't reach Yapfast's own icon, so the badge is its own, after the author's name, with the time on it or in its tooltip.
- The original counts down every second. Here the messages on screen are drawn again every minute (or 30 or 15 seconds, as you choose) while anyone in the member list is timed out, so the time is in minutes.
- Timeouts are read from the open conversation's member list, which is what Yapfast holds: someone who isn't in that list (a large server shows its members a part at a time) shows no badge.
- The member list's badge says when the timeout ends ("until 02:13") rather than a time left that would go stale; the list is asked again (ui.redecorate_members) whenever who is timed out, or until when, changes.
- A timed-out member's profile gets a line saying how long is left and when it ends, drawn for that person as the profile opens (no button, nothing on anyone else's).
- Added: the member list's badge, the profile line, how the time is written, its colour, and how often it counts down.
- The original writes "<time> timeout remaining" in red beside the icon (Discord's --status-danger); here the badge says it in the Red badge colour setting's red (#ed4245 to start with) when it fits an author badge's 24 characters ("2h 13m timeout remaining"), else "27d 23h left", and Badge colour can turn the red to yellow, the accent or muted, which are the theme's own.
