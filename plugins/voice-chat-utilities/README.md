# Voice Chat Utilities

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Voice Tools for a whole voice channel: mention everyone in it, or mute, unmute, deafen, undeafen, disconnect or move all of them, a few at a time so Discord's rate limit isn't hit. A port of Equicord's VoiceChatUtilities.

**Port of** [VoiceChatUtilities](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/equicordplugins/voiceChatUtils) (Equicord, by D3SOX, nickwoah, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Actions before waiting | slider, default 5. How many people are changed before a pause, to stay inside Discord's rate limit. |
| Seconds to wait between batches | slider, default 2. The pause after each batch. |
| Include yourself | Switch, off by default. Mute, deafen and disconnect also act on your own account when you are in the channel (Move all always moves you, as the original). |
| Say how it went | Switch, on by default. A note when a batch is done: how many were changed and how many Discord refused. |

## Permissions

- `people.read`: reads people's profiles
- `servers.read`: reads server details
- `servers.manage`: can change servers you manage

## What differs from the original

- Checked against Yapfast's own features: a person in a call has Yapfast's own Server mute, Server deafen, Move to and Disconnect rows (person_menu.rs, place_menus.rs), one person at a time; nothing acts on a whole voice channel or mentions everyone in it, so the plugin is ported.
- The original is a Voice Tools submenu of a voice channel's menu. A plugin's menu rows are plain rows (Yapfast folds past six under one N more from plugins row), so the seven are separate rows: Mention all Users, Disconnect all, Mute all, Unmute all, Deafen all, Undeafen all, Move all. They show on every voice channel the plugin can read people in (the original has no permission test either); Discord's own permissions decide, and a refusal is counted and its sentence shown.
- The original patches each member's voice state over Discord's REST. Here it is discord.moderate (mute, unmute, deafen, undeafen, disconnect, move), one call per person in the original's order, a batch of Actions before waiting people and then a pause of Seconds to wait, as its two sliders.
- Move all in the original is a submenu of the server's voice channels. A dialog with a drop-down of the server's voice channels that have someone in them replaces it: Yapfast tells a plugin of a voice channel only when people are in it. needs-host-API: the server's empty voice channels in rooms.list. Move all moves you too, as the original does.
- Mention all Users writes <@id> for everyone else in the channel after what is in the open conversation's composer (composer.insert), as the original's insertTextIntoChatInputBox does.
- Added: Include yourself (mute, deafen, disconnect also act on your own account; off like the original) and Say how it went (a note with how many were changed and how many Discord refused).

## Notes

- Muting, deafening, disconnecting and moving other people needs the matching server permissions: Discord refuses otherwise.
