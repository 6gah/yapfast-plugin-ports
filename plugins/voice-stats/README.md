# Voice Stats

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Counts how long you spend in voice calls with each person, while you are in the call together, and shows it on their profile and in a Voice time together menu row. /voicestats lists the people you have talked with the longest. Everything stays on this computer. A port of Equicord's VoiceStats.

**Port of** [VoiceStats](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/voiceStats) (Equicord, by Moowi, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Show it on profiles | Switch, on by default. Adds a line to the profile of anyone you've spent call time with. |
| People listed by /voicestats | integer, default 10 |
| Count time when it is only the two of you | Switch, on by default. Off counts only calls with three people or more. |

## Commands

- `/voicestats search?`: List the people you have spent the most time in calls with
- `/voicestats-reset`: Forget all voice time

## Permissions

- `voice.read`: sees your calls
- `people.read`: reads people's profiles
- `storage`: keeps its own data

## What differs from the original

- A profile that opens shows the time you have spent with that person as a line of its own (drawn for them alone); the user menu has a row that opens it in a dialog, and /voicestats lists the most time.
- Time is added up at each change of the call and every minute while you are in one; people are only counted while you are in the call together.
- Added: an option to count only calls with three people or more.
