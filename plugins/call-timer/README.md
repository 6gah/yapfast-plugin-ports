# Call Timer

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Shows how long each person has been in a voice channel as a badge on their own row under the channel in the sidebar, in every voice channel of your servers. Yapfast's own voice panel already shows how long you have been in the call. A port of BetterDiscord's AllCallTimeCounter and CallTimeCounter and of Vencord's and Equicord's CallTimer.

**Port of** [CallTimer](https://github.com/Vendicated/Vencord/tree/main/src/plugins/callTimer) (Vencord, by Ven, GPL-3.0-or-later); [CallTimer](https://github.com/Equicord/Equicord/tree/main/src/plugins/callTimer) (Equicord, by Ven, MaxHerbold, D3SOX, GPL-3.0-or-later); [CallTimeCounter](https://betterdiscord.app/plugin/CallTimeCounter) (BetterDiscord, by QWERT, KingGamingYT, GPL-3.0-or-later); [AllCallTimeCounter](https://github.com/Max-Herbold/AllCallTimersDiscordPlugin) (BetterDiscord, by Max, nicola02nb, Witwitchy, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Format | 30:23:00:42 / 30d 23h 0m 42s (default: 30:23:00:42). How a time is written. |
| Show seconds | Switch, off by default. Off (as the original) writes the time to the minute and updates the badges every few seconds. |
| Always show the time | Switch, off by default. Off shows a clock on each name's row and the time when you point at it. |

## Permissions

- `voice.read`: sees your calls
- `servers.read`: reads server details
- `channels.decorate`: marks, explains or hides rows in your channel list, the people in voice channels and the room in split view, and hears rows you drag beside the conversation

## What differs from the original

- Yapfast already shows your own time in the call: the voice dock has a live clock beside the call's status, from connecting until you leave (0:42, 12:05, 1:02:03; crates/yapfast-iced/src/call/dock.rs), so this port doesn't badge your own row, and drops Show your time in the call, Say "Time elapsed", Also track yourself (AllCallTimeCounter's Track Self) and the switch for the people's times. Format and Show seconds apply to everyone else.
- Each person's time is a badge on their own row under the voice channel in the sidebar (ui.mark_row with person), where AllCallTimeCounter puts it beside their name, in every server voice channel the sidebar lists, not only the one you are in. Calls in DMs are not timed, as in the original (it skips anything without a server).
- A badge is drawn in Yapfast's own muted badge text, not Discord's bold monospace; Always show the time off draws a clock icon badge with the time as its hover text, as the original's tooltip icon does. The badge holds up to 16 characters, which fits the longest time (30d 23h 0m 42s).
- Who is in a channel comes from Yapfast's voice_join and voice_leave events (the lists the sidebar holds) and one rooms.list at the start, which is the first 200 rooms of the sidebar's own order; people in rooms past those are timed from when they next move. A person who was already in a channel when the plugin started is counted from then, as the original counts from when it first sees them. Moving to another channel starts the time again, as in the original.
- The badges are updated every second with Show seconds and every 5 seconds without it (the original redraws every second either way; the text only changes once a minute then). Only rows whose text changed are sent again. Yapfast stops a plugin that makes more than 1024 host calls in a second and keeps 4096 row marks in all, so one tick sends at most 500 marks and takes turns when more rows changed (a list of 1500 people is marked over three ticks), and at most 3500 people are timed.
- Watch Large Guilds and the original's passive-update bookkeeping have nothing to act on: Yapfast tells the plugin of every voice channel the sidebar lists, large servers included. They aren't offered.
- Show Role Color has nothing to read: voice_join and the room list carry no role colour for a person, so names keep Yapfast's own. It isn't offered. needs-host-API: voice person role colour.
- Format has the original's two forms (30:23:00:42 and 30d 23h 0m 42s); an earlier version of this port had a third '30d 23:00:42' form of its own, dropped for parity (a saved 'compact' still reads as 30:23:00:42). Show seconds and Always show the time default off like Equicord's, where AllCallTimeCounter has them on.
- 1.1.0 drops the strip of rows over the account (the account.panel slot) and the avatars it listed; the people are already in the voice channel list with their own.
