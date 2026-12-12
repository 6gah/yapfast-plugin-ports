# Message Link Tooltip

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Rest the pointer on a link to a Discord message and a line shows what that message says: who wrote it, where, when and its files, if you like. A linked message from a conversation that isn't open is read from Discord, as Discord's own client reads it. A port of Equicord's MessageLinkTooltip. Similar: Message Link Embeds.

**Port of** [MessageLinkTooltip](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/messageLinkTooltip) (Equicord, by Kyuuhachi, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| On link | Switch, on by default. Show tooltip when hovering over message links |
| Characters of the message shown | integer, default 200. A tooltip is one line of at most 280 characters, the author and the place included. |
| Who wrote it | Switch, on by default |
| The channel it's in | Switch, on by default |
| The server it's in, for a link to another server | Switch, on by default |
| When it was sent | Switch, off by default |
| Its files | Switch, on by default |
| Say Loading… until it arrives | Switch, on by default |
| On links in your own messages too | Switch, on by default |

## Permissions

- `messages.read`: reads your messages
- `servers.read`: reads server details

## What differs from the original

- The preview is one line of text, at most 280 characters, rather than the whole message drawn as a message: a tooltip is a line. So the original's Compact / Cozy display choice has nothing to choose between.
- No tooltip on a reply's line or a forwarded message's: nothing a plugin answers reaches the reply line or the forwarded header, and a plugin isn't told a message was forwarded. So the original's On reply and On forward switches aren't offered; On link is.
- Pictures and embeds aren't shown: the line names the linked message's files instead.
- Added: how many characters, the author, channel, server, time and files in the line, a Loading line, and your own messages. The settings are grouped under Tooltips and What a tooltip shows.
