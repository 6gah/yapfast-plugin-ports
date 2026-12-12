# Universal Mention

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Mention anyone you have seen on Yapfast, whether or not they can read the channel: a /mention command that finds people by name or id, and @id turned into a real mention. A port of Equicord's UniversalMention.

**Port of** [UniversalMention](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/universalMention) (Equicord, by justjxke, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Turn @123456789012345678 into a mention when you send | Switch, on by default |
| Remember people from messages you see | Switch, off by default. Equicord's Mention users from any server: /mention searches everyone this plugin has seen write, not just this server. Names and ids only, kept on this computer. Off like Equicord's. |
| Only remember people who wrote to you in DMs | Switch, off by default. Equicord's Only show users you've had DMs with. |
| People remembered | integer, default 2000. Past this many, the earliest by id are forgotten to make room. |

## Commands

- `/mention who`: Put a mention of anyone you have seen into the message box

## Permissions

- `messages.intercept`: can change what you send
- `messages.read`: reads your messages
- `storage`: keeps its own data

## What differs from the original

- The original widens Discord’s @ autocomplete. Yapfast’s autocomplete is its own, so this port adds a /mention command that searches everyone this plugin has seen write (a name or an id) and puts the mention in the message box, and turns a typed @<id> into a real mention when you send.
- Its two switches map onto Remember people from messages you see (the global list) and Only remember people who wrote to you in DMs.
- Remember people from messages you see starts off like Equicord's Mention users from any server.

## Notes

- A mention of someone who cannot see the channel pings nobody and shows as their id on the server side; it works as it does on Discord.
