# At Someone

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Write @someone in a message and it is sent as a mention of a random person from the conversation. Yapfast gives plugins no member list, so it picks from the people who have spoken lately in the conversation. A port of Equicord's AtSomeone.

**Port of** [AtSomeone](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/atSomeone) (Equicord, by Joona, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Trigger | string, default @someone. The word that becomes a mention of someone random |
| Include bots | Switch, off by default. Bots can be picked too |
| Include yourself | Switch, off by default. You can be picked too |
| Pick each time | Switch, on by default. Pick someone new for every @someone in the message, as the original does |

## Permissions

- `messages.intercept`: can change what you send
- `messages.read`: reads your messages
- `servers.read`: reads server details

## What differs from the original

- Yapfast gives plugins no list of a channel's members, so the pick is from the people who spoke in the conversation's last 100 messages and since you opened it; the original picks from everyone who can see the channel.
- Added: the trigger word, whether bots and you can be picked, and whether every @someone gets its own pick.

## Notes

- The person you mention gets a real ping.
