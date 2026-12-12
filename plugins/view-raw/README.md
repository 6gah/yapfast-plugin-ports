# ViewRaw

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

View and copy the raw data of a message, person, profile, conversation, server or role: a View raw row in their menus, and a button on a message's hover bar. A port of Vencord's and Equicord's ViewRaw.

**Port of** [ViewRaw](https://github.com/Vendicated/Vencord/tree/main/src/plugins/viewRaw) (Vencord, by KingFish, Ven, rad, ImLvna, GPL-3.0-or-later); [ViewRaw](https://github.com/Equicord/Equicord/tree/main/src/plugins/viewRaw) (Equicord, by KingFish, Ven, rad, ImLvna, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Message toolbar | heading. The button on a message's hover bar. |
| Show the button | Switch, on by default. A Raw button on a message's hover bar. |
| What the button does | View the raw data / Copy the raw content (default: View the raw data). The original's left click and right click: the button does one, and the message's menu rows do the other. |
| Menu rows | heading. Where View raw is added. |
| Messages | Switch, on by default. View raw and Copy raw content in a message's menu. |
| People | Switch, on by default. View raw in a person's menu. |
| Profiles | Switch, on by default. View raw profile in a profile's menu (their bio, roles, connections and mutual servers). |
| Conversations | Switch, on by default. View raw in a channel's, thread's or group DM's menu. |
| Servers | Switch, on by default. View raw in a server's menu, with its roles, emojis and stickers. |
| Roles | Switch, on by default. View raw in a role's menu. |
| Data | heading. What the raw view holds. |
| Remove sensitive data | Switch, on by default. Leaves out email, phone and other private fields of a person, such as your own email and phone number. |

## Permissions

- `clipboard.write`: copy text to your clipboard when you click something in it
- `messages.read`: reads your messages
- `people.read`: reads people's profiles
- `servers.read`: reads server details

## What differs from the original

- The raw data is what Yapfast holds for a message, person, profile, conversation, server or role (the answers of messages.get, people.get, people.profile, rooms.get, servers.list and servers.details), not Discord's own objects, so some of Discord's fields are not there.
- The original's hover button opens on a left click and copies on a right click (Click Method swaps them). A Yapfast hover button only has a click, so the button does one (setting: View the raw data, or Copy the raw content) and the message's menu rows View Raw and Copy Raw Content do both.
- Show in message context menu is on by default here (off in the original), because the menu is where the second action lives; each other menu row (people, profiles, conversations, servers, roles) has its own switch, added.
- Sort Keys is not a setting: the plugin's JSON library always writes keys alphabetically, which is the original's default.
- Remove sensitive data drops email, phone, store country and personal connection id from a person; Yapfast's own answers rarely carry them. A message logger's added fields (edit history, deleted) are dropped from a message as in the original.
- The dialog shows the JSON in code blocks of 4096 characters each, at most 24 of them (about 90 KB); anything past that is cut in the window and Copy still copies all of it.
- A server's raw data joins its servers.list entry with its roles, emojis and stickers; a role's is its entry in servers.details; a role menu outside a server can't be read.
- needs-host-API: a code cell with its own language/highlighting and a Copy button inside the dialog (the original's CodeBlock has both): the plugin adds Copy buttons at the dialog's end.
- A message's raw data is written the way Discord does: bare ids, and the conversation as channel_id (and guild_id for a server), not Yapfast's d:/discord: ids.
