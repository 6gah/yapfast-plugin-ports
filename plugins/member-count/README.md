# Member Count

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Shows how many members a server has, how many are online and how many are in voice: on the server's tooltip, as a count on its tile if you like, and in a dialog from the server menu (Member count). The online count is the open server's member list; Yapfast does not send a member list's header to plugins. A port of Vencord's MemberCount (Equicord's is the same).

**Port of** [MemberCount](https://github.com/Vendicated/Vencord/tree/ff5810de5ac334c912321d7528d6d923d28c2db5/src/plugins/memberCount) (Vencord, by Ven, Commandtechno, Apexo, GPL-3.0-or-later); [MemberCount](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/plugins/memberCount) (Equicord, by Ven, Commandtechno, Apexo, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Show member count on the server tooltip | Switch, on by default. Adds the counts under the server name when the pointer rests on its tile. |
| Show Member count in the server menu | Switch, on by default. A row in the server tile menu and the server header menu that opens the counts as a dialog. This is where the original draws them in the member list. |
| Count on the server tile | Nothing / Total members / Members online / People in voice (default: Nothing). A small number on each server tile in the server list. |
| Show members online | Switch, on by default |
| Show total members | Switch, on by default |
| Show voice activity with member count | Switch, on by default. People in the server's voice channels you can see, in the dialog. The original leaves it off the tooltip. |
| Also put voice activity on the tooltip | Switch, off by default |
| Count idle members as online | Switch, on by default. Discord counts everyone who is not offline. |
| Count Do Not Disturb members as online | Switch, on by default |
| Numbers look like | 12,345 / 12.3K (default: 12,345) |
| Read the counts again every | slider, default 60. Seconds. Voice activity and the open server's online count; the total is read once per server, and again by this. |

## Permissions

- `servers.read`: reads server details
- `people.read`: reads people's profiles
- `voice.read`: sees your calls

## What differs from the original

- needs-host-API: a member list header slot. The original's widget sits at the top of the member list (Show member count in the member list). Yapfast draws no plugin widget there, so the counts are in the server tile's tooltip (as the original's tooltip option), as a number on the tile if you choose, and in a dialog from the server's menu and its header menu (Member count). The original's member list switch becomes the menu row switch.
- The online count is how many of the open server's member list are not offline (idle and Do Not Disturb are switches), read from people.members, which holds the rows Yapfast has loaded: a very large server's list is loaded a part at a time, so its count can be lower than Discord's. The original keeps a count per server from Discord's member list updates and asks Discord for the others; Yapfast gives a plugin no online count for a server that isn't open, so its tile says ? until you open it (the dialog says so). It is kept for the session.
- The total is Discord's member_count from servers.details, read once per server and again every refresh interval (15 to 600 s), five servers every 0.4 s.
- Voice activity is the people rooms.list shows in the server's voice channels, which are the ones you can see (the original filters by View Channel); it refreshes when someone joins or leaves a call and on the interval. Like the original it is left off the tooltip, with a switch to add it.
- Looks: the dialog uses Yapfast's own dialog and icons (a people icon with the number in green for online and the secondary ink for the rest, a headphones icon for voice) in place of the original's circles and voice glyph; the hover words the original puts on each count (N online in this channel, N total server members, N members in voice) are said out beside each count. The numbers group with commas as English does; Intl's other locales are not copied.
- Added: a number on the server tile (total, online or voice), idle and Do Not Disturb switches, compact numbers (12.3K), which counts show, voice on the tooltip, the refresh interval.

## Notes

- Server Info's rail tooltip can also show the member count; this adds the online and voice counts.
