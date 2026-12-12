# Read All Notifications Button

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Mark every server (and, if you like, your direct messages) read with one button at the foot of the server rail or /read-all. A port of Vencord's ReadAllNotificationsButton with BetterDiscord's options.

**Port of** [ReadAllNotificationsButton](https://github.com/Vendicated/Vencord/tree/main/src/plugins/readAllNotificationsButton) (Vencord, by kemo, GPL-3.0-or-later); [ReadAllNotificationsButton](https://github.com/Equicord/Equicord/tree/main/src/plugins/readAllNotificationsButton) (Equicord, by kemo, KrystalSkull, GPL-3.0-or-later); [ReadAllNotificationsButton](https://github.com/mwittrien/BetterDiscordAddons/tree/master/Plugins/ReadAllNotificationsButton) (BetterDiscord, by DevilBro, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| What the button marks | heading. Yapfast marks only what is unread, so a server or conversation with nothing new is left alone. |
| Servers | Switch, on by default. Mark every server's unread channels read. |
| Muted servers | Switch, on by default. Include servers you muted, as Vencord does. Off: they keep their unread marks. |
| Direct messages | Switch, off by default. Mark your direct messages and group chats read too (the first 200 conversations of the sidebar). |
| Which servers | heading. The original's Server Black List, with an allow list as well. |
| Servers it works on | Every server / All except listed / Only the servers listed (default: Every server). All except listed marks every server except the ones listed. |
| Leave out these servers | server. Their unread marks stay when you press the button. |
| Only these servers | server. The button marks only these servers read. |
| The button | heading |
| Ask before marking | Switch, off by default. Asks for your confirmation before marking anything read. |
| Say what was marked | Switch, on by default. Shows a short note with how many servers and conversations were marked. |

## Commands

- `/read-all what?`: Mark servers and direct messages read

## Permissions

- `notifications.manage`: can mute and mark things read
- `servers.read`: reads server details

## What differs from the original

- Yapfast draws a plugin's rail button with the Plugins glyph and ignores its icon (host bug: the manifest documents a rail item's icon but the rail tile never reads it), so the button shows as Plugins with a tooltip saying Read All; the icon is set to check (the nearest to Equicord's double check) for when that is fixed. Equicord's compact text button and BetterDiscord's text tile are not drawn. Vencord's button sits above the server list; Yapfast's rail items sit at its foot (needs-host-API: rail item position).
- Yapfast gives a plugin no unread or mention counts, so the button asks Discord to mark each server read and a server with nothing new is left as it is. BetterDiscord's separate unread, pinged and muted choices become: Servers, Muted servers (on by default, as Vencord marks every server; off lets muted servers keep their marks) and Direct messages. Its right-click menu isn't possible on a rail button, so /read-all takes servers, dms or all for the same choices.
- Direct messages: BetterDiscord marks only DMs with a mention; here every DM and group chat among the first 200 of the sidebar is marked read Yapfast now says which rooms are unread (rooms.list unread and mentions, host-r19), but only for the server that is open and the DM home, so a server's other channels can't be told from the list, and a DM is marked read without asking whether it was unread..
- Not here: BetterDiscord's Clear Mentions button in the Inbox's mentions popout, because a plugin can't add a button to Yapfast's inbox (needs-host-API: an inbox header slot, and a call that clears the mentions list).
- Added: Server Black List is a picker of your servers by name and icon, with an allow list as well (Servers it works on), a note saying how many were marked, and /read-all.
