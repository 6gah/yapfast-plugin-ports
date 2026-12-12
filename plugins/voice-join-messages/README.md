# Voice Join Messages

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Tells you when your friends (or anyone) join a voice channel, and if you like when they leave or move, with who else is there: a toast you can click to open the channel, a notification or a line in the chat banner, and a chime if you want one. Only you see these messages. Friends and places are chosen from lists. A port of Equicord's VoiceJoinMessages.

**Port of** [VoiceJoinMessages](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/voiceJoinMessages) (Equicord, by Sqaaakoi, thororen, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Friend Direct Messages | Switch, on by default. Receive notifications when your friends join a voice channel |
| Friend Direct Messages Show Members | Switch, on by default. Show a list of other members in the voice channel when receiving a notification of your friend joining a voice channel |
| Friend Direct Messages Show Member Count | Switch, off by default. Show the count of other members in the voice channel when receiving a notification of your friend joining a voice channel |
| Friend Direct Messages Self | Switch, off by default. Receive notifications even if you are in the same voice channel as them |
| System notification | Switch, off by default. Also as a system notification; click it to open the channel. The original's messages could be made silent instead. |
| Ignore Blocked Users | Switch, on by default. Do not send messages about blocked users joining/leaving/moving voice channels |
| Whose joins | Your friends / Everyone you can see (default: Your friends). Your friends, or everyone in the voice channels you can see. |
| Servers and channels | Everywhere except these / Only in these (default: Everywhere except these). The servers and voice channels listed below. |
| Calls in DMs and groups | Switch, on by default |
| Join message | string, default {user} joined {channel}. {user}, {channel} and {server} are filled in. |
| When someone leaves | Switch, off by default |
| Leave message | string, default {user} left {channel} |
| When someone moves to another channel | Switch, off by default |
| Move message | string, default {user} moved to {channel}. {from} is the channel they left. |
| Toast | Switch, on by default. Click it to open the channel. |
| Line in the chat's banner | Switch, off by default |
| Play a chime | Switch, off by default. A rising chime for a join, a falling one for a leave, a step for a move. |
| Chime volume | slider, default 60 |
| Seconds between looks at the voice channels | integer, default 5. Yapfast tells plugins about other channels' calls when asked, so the plugin looks this often. Shorter is quicker and wakes it more. |
| Most messages at once | integer, default 5. The rest are summed up in one. |
| When Yapfast starts, tell who is already in voice | Switch, off by default |

## Permissions

- `servers.read`: reads server details
- `people.read`: reads people's profiles
- `notifications`: shows notifications
- `audio.play`: plays sounds and speech
- `storage`: keeps its own data

## What differs from the original

- The message is a toast (a click opens the channel), a system notification or a line in the chat banner, not a client-side message in the friend's DM: a plugin can't write into a conversation, even only for you. The original's silent option is the notification switch here.
- It notices with a short delay: Yapfast sends plugins no event when someone joins a channel you're not in, so the plugin looks at the voice channels the sidebar lists every few seconds (5 by default, 2 at the quickest), as Yapfast shows them.
- It sees the voice channels in the first 200 rooms Yapfast lists, newest activity first, so a quiet server's voice channel far down the list can be missed.
- Friends are picked from your friends list for Only these friends and Never these people, the original's typed lists of user IDs.
- The count reads "1 other member" and "3 other members"; the original's plural is the wrong way round.
- Added: everyone rather than only friends, leave and move messages, your own words for each with {user}, {channel}, {server} and {from}, servers and channels to leave out or to keep to, DM calls on or off, who is already in voice when Yapfast starts, a chime, a cap on messages at once, and the member count and names said in full.
- The settings page keeps the original's settings first, titled as the original's, and puts what this port adds under Whose joins and where, Messages and How you're told.

## Notes

- The chimes are synthesised by make_sounds.py in this folder.
