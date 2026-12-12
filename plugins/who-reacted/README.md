# Who Reacted

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Shows the avatars of the people who reacted on each reaction of a message, after its count: up to five avatars (hover for names) and how many more, or the same in a card under the message. Yapfast already names the first three on a reaction's hover and lists everyone in View Reactions; this adds the avatars. Choose how many avatars, how many reactions a message may have, and whether blocked people show. A port of Vencord's WhoReacted.

**Port of** [WhoReacted](https://github.com/Vendicated/Vencord/tree/ff5810de5ac334c912321d7528d6d923d28c2db5/src/plugins/whoReacted) (Vencord, by Ven, KannaDev, newwares, paige, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Draw the avatars | On each reaction / In a card under it (default: On each reaction). On the reaction itself, after its count, as the original does; or in a card under the message, one line per reaction. |
| Avatars per reaction | slider, default 5. How many people's avatars are drawn for each reaction; the rest are counted (+3). |
| Skip messages with more reactions than | slider, default 10. The original draws nothing on a message with more than 10 different reactions. Each reaction costs one request to Discord, one every quarter second. |
| Leave out blocked people | Switch, on by default. The original leaves out people No Blocked Messages ignores; this leaves out the people you blocked. |
| Show my own avatar | Switch, on by default |
| Count the rest (+3) | Switch, on by default. Say how many more reacted than the avatars drawn. |

## Permissions

- `messages.read`: reads your messages
- `people.read`: reads people's profiles

## What differs from the original

- Partly built in: hovering a reaction names its first three people, and View Reactions on a message's menu lists everyone (crates/yapfast-core/src/application/reactions.rs, crates/yapfast-iced/src/reactions.rs). What was missing, and is added here, is the row of avatars.
- The original draws up to five small avatars inside each reaction's pill, after the count. Here they go on the pill the same way (16 px round avatars after the count, then +N, the names on hover with the plugin's name, host-r20), or with the Draw the avatars setting in a card under the message, one line per reaction with its emoji (a custom emoji as its picture), the avatars and +N. The avatars are not clickable (the original's Clickable avatars switch opens the profile; a pill's avatars and a card's pictures take no click), so that switch is not here.
- The original's avatars are the people Discord's reaction list has already sent for the reaction; here each reaction's people are asked of Discord with discord.reaction_users, one request every quarter second (as the original's queue sleeps 250 ms), once per message until a reaction on it changes. Messages with more than 10 different reactions get nothing (a setting here, up to 25); every reaction costs one request.
- The original leaves out people No Blocked Messages ignores; this leaves out the people you blocked (a switch).
- Added: how many avatars (1 to 10), skipping your own avatar, the +N count, and the limit on reactions per message.
- Cost: one discord.reactors per message seen (local), then one discord.reaction_users per reaction on it; answers are kept for 400 messages.
