# Send Timestamps

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Send Discord timestamps easily: a calendar button beside the composer opens a picker with every format, and a time typed in backticks (`18:30`), or plainly (5pm, 17.11.2003, in 2 hours), is sent as a timestamp each reader sees in their own time zone. A port of Vencord's and Equicord's SendTimestamps and BetterDiscord's InsertTimestamps and ReplaceTimestamps.

**Port of** [SendTimestamps](https://github.com/Vendicated/Vencord/tree/main/src/plugins/sendTimestamps) (Vencord, by Ven, Tyler, Grzesiek11, GPL-3.0-or-later); [SendTimestamps](https://github.com/Equicord/Equicord/tree/main/src/plugins/sendTimestamps) (Equicord, by Ven, Tyler, Grzesiek11, GPL-3.0-or-later); [InsertTimestamps](https://github.com/Vendicated/BetterDiscordPlugins/tree/main/Plugins/InsertTimestamps) (BetterDiscord, by Vendicated, GPL-3.0-or-later); [ReplaceTimestamps](https://github.com/domi-btnr/BetterDiscordStuff/tree/development/src/plugins/ReplaceTimestamps) (BetterDiscord, by domi.btnr, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Replace times in backticks (`18:30`) | Switch, on by default. A time in backticks, like `18:30` or `6:30 pm` (the backticks included), is sent as a timestamp that shows in each reader's own time zone. A time that isn't real, like `25:00`, is sent as written. |
| A time that has passed means tomorrow | Switch, on by default. At 20:00, `18:30` becomes tomorrow's 18:30, as Vencord does it. Off keeps it today. |
| Replace times and dates written without backticks | Switch, off by default. BetterDiscord's ReplaceTimestamps: 5pm, 17:30, 2003-11-17 and in 2 hours become timestamps. Code, links and mentions are left alone; a backslash (\17:30) keeps one as typed. Off by default: "v1.2 17:30 build" would be converted too. |
| Times (5pm, 5:30 pm, 17:30) | Switch, on by default |
| Dates (2003-11-17, 17.11.2003, 17.11.03) | Switch, on by default. A date and a time next to each other become one timestamp. |
| Relative times (in 5 min, 2 days ago) | Switch, on by default. Units can combine (in 1h 30m, 2 days, 3 hours ago) and are counted from now. |
| A plain time that has passed means tomorrow | Switch, off by default. BetterDiscord keeps a time that has passed on today's date; turn this on to move it to tomorrow. |
| Apply to message edits | Switch, on by default. Also convert what you write when you edit a message. |
| Date order | Day first (17.11.2003) / Month first (11/17/2003) (default: Day first (17.11.2003)). Whether the day or the month comes first in the dates you type. Dates starting with the year always work, and . / - all work as separators. Also read by the picker's date field. |
| Dates without a year (17.11.) | Switch, on by default. Converts dates like 17.11. to this year. Turn it off if prices or versions like 12.05. get converted by mistake. |
| How converted times show | Short (05:30, 17/11/2003) / Long (17 November 2003) / Relative (in 2 hours) (default: Short (05:30, 17/11/2003)). Relative times like in 5 min are always shown relative. |
| Show the Insert timestamp button beside the composer | Switch, on by default |
| Add Insert timestamp to the composer's menu | Switch, on by default |
| The picker starts at | Now / The next full hour / Tomorrow, at this time (default: Now) |
| Offer the short date and time formats (s and S) | Switch, on by default. Vencord's picker offers nine formats; Discord's own documentation lists seven (R t T d D f F). |
| The format the picker starts with | R: relative (in 2 hours) / t: short time / T: long time / d: short date / s: short date and time / S: short date, long time / D: long date / f: long date, short time / F: full date and time (default: f: long date, short time) |
| Show the raw Markdown in the picker | Switch, on by default |
| Put a space after an inserted timestamp | Switch, on by default |

## Keybinds

- Open the timestamp picker (Settings → Keybinds)

## Permissions

- `messages.intercept`: can change what you send
- `clipboard.write`: copy text to your clipboard when you click something in it
- `keybinds`: offers actions you can bind to keys; it never sees your keys
- `servers.read`: reads server details

## What differs from the original

- The format words follow Yapfast's language, not its own 12-hour clock and date-format settings. needs-host-API: app clock/date format read.
- The originals' picker is a native date-and-time control; Yapfast has none, so the dialog has a date field (2026-12-24, or the order the Date order setting says) and a time field (18:30 or 6:30 pm), with Now, +1 hour, +1 day and +1 week buttons to move them. A field that can't be read is replaced by today's date or the time now, and the dialog says so.
- The picker's format buttons show each format spelled out in English (the 24-hour clock and day-first dates, or the 12-hour clock and month-first dates when Yapfast's language is US English), not in the reader's language the way Discord draws a real timestamp; the message in the chat shows the real thing.
- Yapfast can say its computer's offset from UTC now but not its calendar rules, so a time that would cross a daylight-saving change (a `HH:MM` that rolls to tomorrow, or a relative time days away) is worked out with today's offset and can be an hour off. Typed absolute times use the offset of now.
- Vencord replaces `HH:MM` anywhere in the message, even inside a code block; this does the same for the backticked form (that is its syntax) but the plain shortcuts leave code, links, URLs and mentions as written, as ReplaceTimestamps does.
- Vencord reads 12-hour times through the browser's date parser; this accepts 1 to 12 with am/pm and 0 to 24 without (24:00 is the next midnight), so `0:13PM` and `25:00` are sent as written, as in Vencord's own examples.
- BetterDiscord's ReplaceTimestamps also converts the first message of a forum post; Yapfast has no hook for a new post, so only sent messages and edits are converted.
- Added: the plain shortcuts as an opt-in with a switch each for times, dates and relative times; a switch for tomorrow-rolling per syntax; the picker's start moment, starting format, the short date-time formats (s and S) as a switch, a Copy button next to Insert, the raw Markdown as a switch, a space after the inserted timestamp as a switch; an Insert Timestamp row in the composer's menu, a keybind, and a Try it box on the settings page.
