# Timezones

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Shows the local time of users in profiles and message headers. Set someone's timezone from their menu, and read the timezones people shared on timezone.creations.works. A port of Equicord's Timezones.

**Port of** [Timezones](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/timezones) (Equicord, by Aria, creations, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Show Own Timezone | Switch, on by default. Show your own timezone in profiles and message headers |
| 24h Time | Switch, off by default. Show time in 24h format |
| Show Timezone Info | Switch, on by default. Show timezone info next to time |
| Show Message Header Time | Switch, on by default. Show time in message headers |
| Recipient Timezone In Dms | Switch, off by default. In DMs, show the recipient's timezone on your messages |
| Show Profile Time | Switch, on by default. Show time in profiles |
| Use Database | Switch, on by default. Enable database for getting user timezones |
| Database URL | string, default https://timezone.creations.works. Database URL for timezone storage (its list is read at /list). |
| Prefer Database Over Local | Switch, on by default. Prefer database over local storage for timezones |
| Show Local Timezone | Switch, off by default. Show Local Timezone instead of just local |
| Show seconds | Switch, off by default |
| Read the database again after this many hours | integer, default 12 |

## Permissions

- `storage`: keeps its own data
- `network`: connects to the sites it lists, and can have Discord open links to them as you
- `people.read`: reads people's profiles
- hosts: `timezone.creations.works`

## What differs from the original

- The time on a message is a small badge after the author's name (Yapfast's author line takes plugin badges, not text beside the timestamp), with the long time on hover, as the original's tooltip.
- A profile gets its person's time as it opens, as a line in a section drawn for that person alone (ticking each minute for an hour), rather than a pill over the banner's corner.
- Set Local Timezone's dialog searches with a field over a drop-down of at most 64 zones (the search's matches, or the chosen zone's region), rather than one searchable select of every zone.
- Zones are worked out from each IANA zone's current rule (the plugin carries its own table, as WebAssembly has no Intl), so a message from before a country changed its rules can be an hour off.
- The zone's short name is tzdata's (CET, EST, JST, or UTC+3 where tzdata has none) rather than the browser's, and the long time is written as Yapfast's own (Thursday 1 January 2026, 13:00).
- The database is read from timezone.creations.works only: a plugin's manifest names its hosts exactly, so the original's Database URL setting isn't offered. Set Timezone on Database and Reset Database Timezone need the site's Discord sign-in, which keeps a session cookie; plugins can't hold cookies, so they are left out and the page says so, and the start-up notice asking to set yours isn't shown.
- In DMs, the recipient's time on your messages needs one of their messages on screen first, because Yapfast doesn't name a DM's other person to a decoration.
- Added: a list of everyone's local timezones on the plugin's page with Change and Delete, a friend picker, Their local time in a person's menu, seconds, and how often the database is read again.
- Added Database URL (Equicord's database URL for timezone storage).
