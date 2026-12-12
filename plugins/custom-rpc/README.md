# Custom RPC

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Show any activity you like on your profile: playing, streaming, listening to, watching or competing in a name of your choosing, with two lines of detail, a timer, a party size, pictures and up to two link buttons. Turn it on and off with /rpc. A port of Vencord's CustomRPC.

**Port of** [CustomRPC](https://github.com/Vendicated/Vencord/tree/main/src/plugins/customRPC) (Vencord, by captain, AutumnVN, nin0dev, c0nnorgg, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Enable Presence | Switch, on by default. Whether to show the presence |
| Activity Type | Playing / Streaming / Listening / Watching / Competing (default: Playing) |
| Application ID | string. Your own Discord application's ID, for pictures uploaded to it. Empty uses Yapfast's. |
| Application Name | string, default Yapfast |
| Detail (line 1) | string |
| State (line 2) | string |
| Stream link | string. Twitch or YouTube, only if activity type is Streaming. |
| Party Size | integer, default 0 |
| Maximum Party Size | integer, default 0. 0 for no party. |
| Party ID | string |
| Large Image URL/Key | string. An https:// address, or an asset name of your application. |
| Large Image Text | string |
| Small Image URL/Key | string |
| Small Image Text | string |
| Button1 Text | string |
| Button1 URL | string |
| Button2 Text | string |
| Button2 URL | string |
| Timestamp Mode | None / Since Yapfast started / Current time, no reset / Custom (default: None). Current time shows your current time and does not reset after 24 hours. |
| Start Timestamp (in seconds) | integer, default 0 |
| End Timestamp (in seconds) | integer, default 0. 0 for none. |

## Commands

- `/rpc on?`: Turn your custom activity on or off

## Permissions

- `activity.set`: shows an activity of its own on your profile, which everyone who sees you on Discord sees
- `storage`: keeps its own data

## What differs from the original

- The timer starts when Yapfast started, or at times you give; a plugin has no clock of its own, so "since now" is the first event it sees.
- Settings are one field per row in groups (Activity, Images, Buttons, Time), not Vencord's pairs side by side; times are Unix seconds, not milliseconds; the warning card when the presence is off has no Enable Presence button (the switch is below it), and there is no Activity Sharing card.
- The preview is a card with what the activity says, its picture and its buttons, not Discord's own activity view.
- No Detail URL, State URL or clickable image URLs: Yapfast's activity.set has no fields for them.
- Vencord's profiles are here (Profile select with Add profile, Profile name, Delete profile with its confirm); Equicord's Save / Load / Delete presets are the same idea and aren't added beside them. Switching a profile writes its fields into the settings, so the form always shows the selected one.
