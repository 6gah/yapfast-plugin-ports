# Show Hidden Channels

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Lists the channels of a server you can't see, who is connected to the private voice ones and who may see them, and marks them with an eye or a lock in the channel list. A port of Vencord's ShowHiddenChannels (also Equicord's).

**Port of** [ShowHiddenChannels](https://github.com/Vendicated/Vencord/tree/ff5810de5ac334c912321d7528d6d923d28c2db5/src/plugins/showHiddenChannels) (Vencord, by BigDuck, AverageReactEnjoyer, D3SOX, Ven, Nuckyz, Nickyux, Rini, GPL-3.0-or-later); [ShowHiddenChannels](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/plugins/showHiddenChannels) (Equicord, by BigDuck, AverageReactEnjoyer, D3SOX, Ven, Nuckyz, Nickyux, Rini, Oggetto, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Channel style | Classic / Muted (default: Classic). The style used to display hidden channels: as any other, or faded as a muted channel is. |
| How hidden channels are marked | Lock in the icon's place / Eye icon on the right / Lock icon on the right (default: Lock in the icon's place). The mode used to display hidden channels. Yapfast's own Settings > Discord > Show channels you can't access lists them with a lock in place of the channel's icon; this adds a mark after the name. Marks show only where Yapfast lists the channel. |
| Info button on the row | Switch, on by default. A button on a hidden channel's row, shown under the pointer, opens what is known of it. |
| Group the list by category | Switch, on by default. The Hidden channels list puts each channel under its category. |
| Show who can see a channel | Switch, on by default. The roles that may see it, as far as Discord says (it often says nothing). |
| Show who is connected | Switch, on by default. The people in a hidden voice channel's call, as the sidebar knows them. |

## Permissions

- `servers.read`: reads server details
- `channels.decorate`: marks, explains or hides rows in your channel list, the people in voice channels and the room in split view, and hears rows you drag beside the conversation

## What differs from the original

- Checked against Yapfast's own features: Settings > Discord > Show channels you can't access already lists the hidden channels, locked, in the channel list (Vencord's Plain style with Lock Icon). So that part is not ported; only what Yapfast doesn't do is: the eye or lock on the right of the row (Equicord's show modes), and the lock screen's facts.
- The original replaces a hidden channel's page with a lock screen. A plugin can't draw in place of a channel, so the same facts are in a dialog: Hidden channels on a server's menu (or the server header's), and an eye button on a hidden row (shown under the pointer) that opens that channel's details. The dialog lists every hidden channel of the server under its category, with its kind and, as the original's note says, only what Discord still sends: since Discord's channel obfuscation the names, topics and messages are hidden, so the list says so.
- Who can see a channel and who is connected to a hidden voice channel are shown as far as Yapfast knows them (the overwrites Discord sent, and the sidebar's list of who is in a call); both are often empty.
- Marks (the eye or lock) and the info button show only on rows Yapfast lists, so Settings > Discord > Show channels you can't access has to be on for them; the list in the dialog works without it.
- The original's Muted channel style (Equicord's channelStyle) draws a hidden row faded, in the muted ink (ui.mark_row muted, host-r20), where Yapfast lists the row. The original's slowmode, bitrate, region, video quality, forum layout and thread-archive lines are gone with Discord's change (the channel is sent with no details), and Yapfast has no call for them. The original also hides a hidden channel's unread box and its call and chat buttons; Yapfast's hidden rows have none.
- Changes of the settings apply at once (the original asks for a restart).
