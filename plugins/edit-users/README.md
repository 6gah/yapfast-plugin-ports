# Edit Users

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Change how anyone looks to you alone: their name, name colour, avatar, banner and pronouns. Edit someone from their menu, or pick them on the plugin's page. Nobody else sees it. Yapfast's own friend nickname (person menu) covers friends in the DM and friends lists only; this changes anyone, wherever they are drawn. A port of BetterDiscord's EditUsers and Equicord's CustomUserColors.

**Port of** [EditUsers](https://betterdiscord.app/plugin/EditUsers) (BetterDiscord, by DevilBro, see the original); [CustomUserColors](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/customUserColors) (Equicord, by mochienya, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Color in servers | Switch, on by default. If names, colors and pictures should be changed within servers. Off, only in DMs and on their profile. |
| Color in direct messages | Switch, on by default. If names, colors and pictures should be changed in DMs and group DMs. Off, only in servers. |
| Messages | Switch, on by default. Change users in the author line of messages. |
| Mentions | Switch, on by default. Change users when they are mentioned in a message. |
| Member list | Switch, on by default. Change users in the member list. |
| Voice list | Switch, on by default. Change users among the people in a call. |
| Typing strip | Switch, on by default. Change users in who is typing. |
| Profile | Switch, on by default. Change users on the profile card and the full profile. |
| People (old) | A list: User ID, Name, Name colour, Avatar picture address, Banner picture address, Pronouns. Moved to Changed Users on the plugin's page. |

## Permissions

- `people.read`: reads people's profiles
- `storage`: keeps its own data

## What differs from the original

- Yapfast already lets you give a friend a nickname (person menu, Add or Change friend nickname: place_menus.rs, discord_account.rs), which Discord keeps on your account and Yapfast shows in the DM list and friends list. This port doesn't repeat that: its Name is for what the nickname can't do, renaming anyone (not only friends) on this PC alone, in chat, the member list, mentions, the voice list and the profile. Yapfast has nothing for another person's colour, avatar, banner or pronouns, which are only editable on your own profile, so those are all this port's.
- Name, colour, avatar, banner and pronouns; EditUsers' tag, custom status and per-server nickname rules are not here.
- Yapfast's person menu has no submenus, so Local User Settings is one row, and Reset User is a button in its window (without the original's confirm) rather than a second row.
- Edit from a person's menu, or pick them by name on the plugin's page, where Changed Users lists everyone edited (avatar, name, what changed, Edit and Remove) with Reset all, which asks first, as BetterDiscord's settings. The old typed User ID list moved into it once.
- BetterDiscord's "Change Users in" has six places here, not its 23: messages, mentions, member list, voice list, typing strip and profile (the places Yapfast draws a person in), each a switch on the page and all on by default; Direct Messages and Equicord's Dm List have no switch of their own. Color in servers is Equicord's.
- The name colour is Yapfast's colour field (swatch, code and a row of colours) rather than Discord's colour picker; only a whole #rrggbb or #rgb is kept.
- Added Color in direct messages beside Color in servers (EditUsers' two 'Change Users in' types).

## Notes

- Yapfast asks once per person and keeps the answer for five minutes, and a plugin can't tell it something changed: an edit or a looked-up picture shows the next time it asks.
