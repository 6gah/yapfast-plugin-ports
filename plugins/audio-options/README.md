# Audio Options

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Download a voice message or copy its address from its menu, play voice messages at a speed you choose (0.5 to 2 times, pitch kept) and start them, sounds and videos in the timeline again when they end. A port of BetterDiscord's AudioOptions, which adds an options button to voice messages.

**Port of** [AudioOptions](https://github.com/zrodevkaan/BDPlugins/tree/586d86b9df7d56a7cb11a80490f8f8db7f39bafa/Plugins/AudioOptions) (BetterDiscord, by Kaan, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Choose the voice message speed | Switch, off by default. Each voice message starts at the speed below. Yapfast's own speed button still shows and changes its own speed for the message playing; the next one starts at this speed again. Off leaves the speed as Yapfast has it. |
| Voice message speed | slider, default 1.0. 0.5 to 2 times as fast; the pitch is kept. |
| Play again when it ends | Switch, off by default. Voice messages, and sound files and videos in the timeline, start again when they end. Off leaves it as Yapfast has it. |

## Permissions

- `clipboard.write`: copy text to your clipboard when you click something in it
- `files.save`: saves files where you choose
- `media.read`: reads attachments and pictures
- `messages.read`: reads your messages
- `servers.read`: reads server details
- `ui.modify`: can change Yapfast's interface

## What differs from the original

- Yapfast already has part of this: a voice message has a speed button that cycles 1, 1.5 and 2 times (Application::CycleVoiceMessageSpeed, yapfast-core application.rs:2052). This port adds a speed of your own (0.5 to 2 times, pitch kept) that every voice message starts at. It is off by default (the original has no speed), and it applies only when a voice message starts (application/messages.rs:416-424): Yapfast's speed button still shows its own speed, reads 1x while the message plays at the plugin's speed, and changes the playing message until the next one starts at the plugin's speed again. needs-host-API: voice_speed shown on the player's speed button and kept over TuneVoiceMessage.
- The original adds an options button next to each voice message. Yapfast has no per-message button for plugins, so Download Audio and Copy Audio URL are rows in the voice message's right-click menu instead (Download opens the save dialog; the file is read from what Yapfast holds or fetched through its own session, so a very large one is refused). The original's Enable/Disable Loop per message is the 'Play again when it ends' setting here.
- Loop is one switch for voice messages, sounds and videos in the timeline (host ui.media_options voice_loop and video_loop), off by default, as in the original. When off the plugin leaves Yapfast's own behaviour. The first plugin to set a field wins it.
- Added: the voice message speed (the original has none), and a switch to leave the speed as Yapfast has it.

## Notes

- Play a voice message in any room; it plays at the speed set here.
