# Edit Channels

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Rename a channel, a category or a DM for your own eyes, and give it a colour. Right-click it and choose Local channel settings, or pick one on the plugin's page. The new name shows in the sidebar and for the channel's mentions in messages; Discord and everyone else keep seeing the real one, and Reset takes it back. A port of BetterDiscord's EditChannels.

**Port of** [EditChannels](https://github.com/mwittrien/BetterDiscordAddons/tree/a0bc89713a2a92af1a1f42311c3442d56269cc4d/Plugins/EditChannels) (BetterDiscord, by DevilBro, see the original). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Look | heading |
| Colour the name | Switch, on by default. The channel's, thread's or DM's name in the list, and a category's heading, in the colour you chose. |
| Colour the channel icon | Switch, on by default. A # mark in the colour you chose after the channel's name (the original colours the icon itself). |
| Add original tooltip | Switch, on by default. Hovering over a renamed channel also says the name Discord gives it. |
| Change channels in | heading |
| Channel and DM list | Switch, on by default. The sidebar's channels, categories, threads and the DM list. |
| Mentions | Switch, on by default. A channel mentioned in a message reads with its new name. The mention becomes plain words, so it no longer opens the channel. |

## Permissions

- `servers.read`: reads server details
- `messages.read`: reads your messages
- `messages.filter`: can hide messages from you
- `channels.decorate`: marks, explains or hides rows in your channel list, the people in voice channels and the room in split view, and hears rows you drag beside the conversation
- `ui.modify`: can change Yapfast's interface
- `storage`: keeps its own data

## What differs from the original

- Checked, not built in: Yapfast has no local channel, category or DM rename (a rename in a channel's settings changes it for everyone and needs the permission). So this adds a local name and colour for any channel, thread, category or DM.
- The new name shows where Yapfast's sidebar lists the row (ui.mark_row name: a channel, a thread, a category by its id, a DM or group chat) and for a channel's mention under messages (the mention becomes the plain words '#new name', so it no longer opens the channel; the Mentions switch). BetterDiscord's other places (chat textarea placeholder, channel header, empty chat, system messages, recent mentions, thread overview, quick switcher, search, autocomplete, the app's title) have no switch here because Yapfast gives a plugin no way to change them: needs-host-API: a channel name override everywhere a room is named (header, composer placeholder, switcher, search, mentions popout). Only 'Channel/Group List' and 'Mentions' are kept.
- The colour you choose is drawn on the name in the channel and DM list and on a category's heading (ui.mark_row colour, host-r20), as the original colours the name; with 'Colour the channel icon' (BetterDiscord's 'Change Color of Channel Icon') a # mark in that colour follows the name, since a row's own icon can't be coloured. With 'Colour its channels the same' (the original's Inherit colour) its channels carry the colour. The colour isn't drawn on the mention, the header or the search (see the places above).
- The group chat icon (a picture address, and its Remove switch) is not ported: needs-host-API: a DM row's picture override (ui.mark_row has name, line, badges, but no icon).
- Yapfast's menus have no submenus, so BetterDiscord's Local Channel Settings submenu is two rows, Local Channel Settings (a window with the name, the colour and, on a category, Inherit colour) and Reset Local Channel Settings (nothing happens, and it says so, for a channel you never changed; the original greys it out). They are in a channel's, thread's, group chat's and category's menu, with no confirm, as shift-click in the original; the page's Reset all asks first.
- 'Add original tooltip' puts 'Originally <name>' on the row's tooltip when it is renamed, as the original shows the real name when hovering the changed header. The page lists Changed Channels (each with Edit and Remove), a picker of the sidebar's channels, categories and DMs by name (same names show their server), and Reset all.
- A DM with one person is renamed on the DM list only: its name there is the person's, and Yapfast gives a plugin no other place to rename it.

## Notes

- A channel or category the account leaves, or that is deleted, keeps its saved edit but nothing is drawn for it.
