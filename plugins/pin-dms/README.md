# Pin DMs

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Pin direct messages and group chats into named, coloured categories at the top of your DM list. Right-click a DM and choose Pin DM to pin it, move it, or start a category; each pinned DM carries its category as a badge, with an Unpin button under the pointer, and a category can fold down to its first DM. Order a category by the last message or by hand, fold the other DMs away, and manage everything on the plugin's page. A port of PinDMs (Vencord, Equicord, BetterDiscord).

**Port of** [PinDMs](https://github.com/Vendicated/Vencord/tree/ff5810de5ac334c912321d7528d6d923d28c2db5/src/plugins/pinDms) (Vencord, by Vendicated, Aria, GPL-3.0-or-later); [PinDMs](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/plugins/pinDms) (Equicord, by Vendicated, Aria, GPL-3.0-or-later); [PinDMs](https://github.com/mwittrien/BetterDiscordAddons/tree/2c2b9cde5a745efcca3d40dae4a6dd644d8ef391/Plugins/PinDMs) (BetterDiscord, by DevilBro, see the original). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Order | heading |
| Order pinned DMs by | Most recent message / Custom (default: Most recent message). Which order the DMs of a category are listed in. Custom: move them from the DM's menu or this page. |
| A new pin goes | To the end / To the start (default: To the end). Where a DM you pin lands in a category's own order, as BetterDiscord puts it first and Vencord last. |
| On a pinned DM | heading |
| A heading for each category | Switch, on by default. The DM home groups a category's DMs under a heading of its name, as the original's collapsible headers; the heading folds as a category's does. Off, the DMs are only sorted together. |
| Name the category on every pinned DM | Switch, off by default. A badge in the category's colour after each pinned DM's name, beside the heading drawn in that colour. Off with headings, no badge; off without, only the first DM of a category carries it. |
| The category's badge | Tinted / Solid / Words only (default: Tinted) |
| Show how many DMs a category holds | Switch, on by default. A count badge on the first DM of each category. |
| Show the unread mentions of a category | Switch, on by default. The mentions across the category's DMs, on its first DM. |
| An unpin button on pinned DMs | Switch, on by default. Shown while the pointer is on the row. |
| A fold button on a category's first DM | Switch, on by default. Folds the category down to that DM, or opens it again. The open DM always shows. |
| The other DMs | heading |
| Let the other DMs be folded away | Switch, off by default. Adds a switch below, and a row in the Pin DM window, that hides every DM that is not pinned. The open DM always shows. |
| Fold the other DMs away | Switch, off by default |
| A category of group chats | Switch, off by default. Every group chat that is not pinned goes in a category of its own, as BetterDiscord's predefined Groups. |
| Its name | string, default Groups |
| Loading | heading |
| Look up the last message of each pinned DM at start | Switch, on by default. One message each, five at a time, three seconds apart, so Most recent message order is right from the start. Off, it follows messages that arrive while Yapfast runs. |

## Permissions

- `servers.read`: reads server details
- `messages.read`: reads your messages
- `channels.decorate`: marks, explains or hides rows in your channel list, the people in voice channels and the room in split view, and hears rows you drag beside the conversation
- `ui.modify`: can change Yapfast's interface
- `storage`: keeps its own data

## What differs from the original

- Checked, not built in: Yapfast keeps no pinned-DM categories of its own (Discord's own pinned DMs are a different, account-wide list that stays first).
- Each category is a section heading on the DM home (ui.mark_row section, host-r20), with its DMs under it after Discord's own pinned DMs, and the heading folds as a category's does (the window's fold keeps the open DM and unread ones). The heading is drawn in the category's colour (ui.mark_row section_colour, host-r20), and Discord's own Direct Messages heading moves under the categories as the original moves Discord's header; the colour is also a badge after each pinned DM's name (a switch, off by default), with a pin count and the unread mentions of the category on its first DM, and a tooltip (category, how many, place). Dragging is not possible: BetterDiscord's drag and drop is the Move up / Move down rows and buttons. On a host without section headings the DMs are only sorted together and the first DM of a category carries its name as a badge.
- Folding a category hides all of its DMs except the first, which stays as its stand-in with a +N badge and an Open button (the open DM always shows), where the original leaves only the header. Checked: ui.mark_row `hidden` can hide every row of a section, but Yapfast draws a section's heading only over a DM that is shown, so hiding the last row takes the header away too; the header's own fold (a click on it) leaves only the open and unread DMs, and a plugin can't press it. needs-host-API: keep a section's heading while all its rows are hidden, or let a plugin fold a section's heading. The original's 'Can collapse DM section' hides every unpinned DM the same way, and is kept (a switch, and a row in the Pin DM window), with the open DM still shown.
- Yapfast's DM menus have no submenus, so the original's Pin DMs submenu (Add Category, one row per category, Unpin DM, Move Up, Move Down) is one Pin DM row that opens a window with the same choices; BetterDiscord's 'Unpin DM' is also a button under the pointer on each pinned DM. The window is the same for a person's DM and a group chat. A person's own menu (Vencord's user-context entry) has no DM row to pin, so Pin DM is in the DM's menu only.
- Categories are made and edited in a window with a name and a colour (any colour, as the original's picker, with Yapfast's own row of colours); they are also managed on the plugin's page (edit, move up and down, fold, delete, each DM's move and unpin, Unpin all asks first, as BetterDiscord does).
- Most recent message order is the app's own: a pinned DM sorts by the last message Yapfast has seen (asked once for each of the first 25 pinned DMs at start, five at a time three seconds apart, then every new message), not by Discord's private sort. BetterDiscord's 'pinned at' order is Custom with 'A new pin goes to the start'.
- Not ported, needs-host-API: the friends sidebar (Vencord/Equicord's pinned DMs section and its 'show pinned group DMs' switch: Yapfast has no friends sidebar to draw in), BetterDiscord's pin to the server list (the little pin icon and recent order of the guild list: Yapfast's rail has no DM tiles, so only its channel list order exists) and its predefined Friends, Blocked and Bots categories (a DM row says no person, so a plugin cannot tell whose DM it is: needs the person on rooms.list). Its predefined Groups category is kept, as a switch. Switching accounts keeps one list, since Yapfast's plugin storage is per profile already.
- Added: the badge's look (tinted, solid, words), the new pin's place, the lookup switch, the Unpin and fold button switches.

## Notes

- A pinned DM Yapfast does not list (a DM you closed) keeps its pin and is marked again when it comes back.
