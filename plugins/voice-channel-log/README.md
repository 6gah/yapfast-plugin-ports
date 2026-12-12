# Voice Channel Log

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Keeps a log of what happens in the voice call you are in, with joins, leaves, mutes, deafens, cameras and screen shares, and shows it with /vclog. A port of Equicord's VoiceChannelLog.

**Port of** [VoiceChannelLog](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/voiceChannelLog) (Equicord, by Sqaaakoi, thororen, verticalsync., Moxxie, fres, Amy, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Log Join Leave | Switch, on by default. Log when users join, leave, or move between voice channels. |
| Log Mute Deafen | Switch, on by default. Log when users are server muted or deafened. |
| Log Video | Switch, on by default. Log when users turn their camera on or off. |
| Log Stream | Switch, on by default. Log when users start or stop screensharing. |
| Ignore Blocked Users | Switch, off by default. Do not log blocked users. |
| Log when users mute or deafen themselves | Switch, on by default |
| Log what you do yourself | Switch, on by default |
| Entries kept per channel | integer, default 200 |
| Times in this computer's time zone | Switch, on by default |
| Hours from UTC, when not the computer's | integer, default 0 |

## Commands

- `/vclog`: Show the log of the voice channel you are in, or the last one you were in
- `/vclog-clear`: Forget the voice channel logs

## Permissions

- `voice.read`: sees your calls
- `storage`: keeps its own data
- `people.read`: reads people's profiles

## What differs from the original

- Not logged: soundboard sounds and embedded activities, which Yapfast does not tell plugins about, so Log Soundboard, Log Activity, Soundboard File Type and Soundboard Volume aren't offered.
- The log opens from a button in the call's controls (or with /vclog) rather than the call header, and is kept per channel on this computer.
- People already in the call when you join are logged as already here.
- Only the call you are in is logged; Yapfast tells plugins nothing about other voice channels.
- Each entry shows the person's initial instead of their avatar (Yapfast's call state carries no avatars), and a muted Yapfast icon for the kind of event (an arrow in or out, a slashed microphone or speaker, a picture for a camera, an eye for a screen) instead of the original's coloured ones, with the time and how far into the call it is ("12m into the call") at the row's end instead of before the icon.
- Times are in this computer's time zone, as Yapfast tells it; a switch turns that off for hours from UTC of your own.
- Added: logging people's own mutes and deafens apart from server ones, leaving out what you do yourself, and how many entries a channel keeps.
