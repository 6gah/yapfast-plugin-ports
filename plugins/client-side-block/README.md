# Client Side Block

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Hide everything chosen people write, only on your side, without blocking them on Discord: add them by id or from their menu, and pick which servers it applies to. A port of Equicord's ClientSideBlock.

**Port of** [ClientSideBlock](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/clientSideBlock) (Equicord, by Samwich, KamiRu, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Guild Black List | string. Guild ids to disable functionality in |
| Guild White List | string. Guild ids to enable functionality in. Empty works in every server. |
| Hide In DMs | Switch, on by default. Should messages from blocked users also be hidden in DMs and group chats |
| Users To Block | string. Kept for older versions: moved once into Users To Block on the plugin's page. |

## Commands

- `/hidden-people`: List the people hidden by Client Side Block

## Permissions

- `messages.filter`: can hide messages from you
- `storage`: keeps its own data
- `servers.read`: reads server details
- `people.read`: reads people's profiles

## What differs from the original

- Hides the messages of the people you list. The member list, voice channels, role headers and replies to hidden people are drawn by Yapfast and a plugin can’t hide them, so those stay.
- Yapfast already hides messages from people you blocked on Discord (Settings > Discord), so the original’s switch for Discord’s own blocks is left out.
- Added: a Hide or show this person row on a person’s menu (one row that flips them, with a toast saying which way, as Yapfast can’t show a row only for hidden people), a /hidden-people list of the hidden people, and a list of servers to hide in or leave alone.
- Guild Black List and Guild White List are lists of your servers picked by name, with their icons, not typed ids; ids typed into them before still count. Users To Block is a list of people picked by name with their avatars (or from a person's menu); typed ids and menu picks of older versions are moved into it once. Not here: Hide Vc, Hide Blocked Users (everywhere), Hide Empty Roles, Blocked Reply Display and showing a collapsed row instead of hiding fully (Hide Blocked Messages off): Yapfast draws those parts itself.

## Notes

- Hiding is on your screen only, and the other person can still see your messages.
