# Reaction Timestamps

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Remembers when each reaction was added while Yapfast is open and shows it: a Reaction times row on a message's menu opens a list of each person's reaction, their name, username and the time ("ada at 29 Nov 2026, 01:02:03"). Only reactions added while Yapfast was open have a time, as in the original. A port of Equicord's ReactionTimestamps.

**Port of** [ReactionTimestamps](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/equicordplugins/reactionTimestamps) (Equicord, by Kurt, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Show the date | Switch, on by default. The original shows the date and the time; off shows only the time. |
| Show seconds | Switch, on by default |
| Clock | Follow the language / 24 hours / 12 hours (default: Follow the language). Follow the language is what the original does: 12 hours in US English, 24 hours elsewhere. |
| Date order | Follow the language / Nov 29, 2026 / 29 Nov 2026 (default: Follow the language). Follow the language is what the original does: Nov 29, 2026 in US English, 29 Nov 2026 elsewhere. |
| Reactions remembered | slider, default 2000. The original remembers 2000; the oldest are forgotten first. |
| Keep times after Yapfast closes | Switch, off by default. Stores the times on this computer; off forgets them when the plugin stops, as the original does. |

## Permissions

- `messages.read`: reads your messages
- `people.read`: reads people's profiles
- `storage`: keeps its own data

## What differs from the original

- Checked: not built in (View Reactions lists people but says nothing of when they reacted).
- The original writes "<username> at <time>" under each name in Discord's reaction popout. Yapfast's reaction list is its own window that a plugin can't add lines to, so the times are in a dialog opened from the message's menu (Reaction times): each person's reaction under its emoji, with their name and "username at <time>".
- As in the original, only reactions added while the plugin was running have a time (Discord never says when an older one was added), a removed reaction loses its time, and the oldest are forgotten first (2000, a setting up to 20000).
- Times are local (the system's offset), written as the original's medium date and time are: Nov 29, 2026, 1:02:03 AM in US English, 29 Nov 2026, 01:02:03 in the other languages (the month names are English whatever the language, since Yapfast does not give plugins the system's date formatting).
- Added: a switch to keep the times on this computer after Yapfast closes (off, as the original forgets them when it stops), the date and seconds switches and the clock and date order choices (both follow the language, as the original does).
- The names come from people.get, one call per person the first time the dialog lists them.
