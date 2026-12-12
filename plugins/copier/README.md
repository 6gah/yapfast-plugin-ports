# Copier

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

A Copy… row on the menus of messages, people, conversations, servers and roles that opens a list of what Yapfast's own menus don't copy: mentions, names, a message's text as a quote, profile and canary/ptb links, role IDs, custom formats. Yapfast already copies a message's text, link and ID, a server's and channel's link and ID, and a person's ID. A port of BetterDiscord's Copier. Similar: Export Messages (saves messages to a file), Copy User Mention.

**Port of** [Copier](https://betterdiscord.app/plugin/Copier) (BetterDiscord, by Strencher, domi.btnr, see the original). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Toolbar button | Switch, on by default. Shows a button in the message toolbar (the hover bar) that copies a message's raw text. The Copy dialog has its custom format. |
| User format | string, default **$name** - Created at: `$creation`. Replacements: $id $name $tag $discriminator $creation $avatar. |
| Message format | string, default `$author` **$timestamp**\n> $message. Replacements: $authorId $authorTag $authorMention $author $message $id $timestamp $channelId $channelMention. \n starts a new line. |
| Server format | string, default **$name** with `$members`. Replacements: $id $name $icon $members $creation. $members stays empty: Yapfast doesn't know a server's member count. |
| Channel format | string, default #$name in **$server**. Replacements: $id $name $type $serverId $server $creation $channelMention. |
| Voice channel format | string, default **#$name** in **$server** with `$usersConnected` connected users.. Replacements: $id $name $type $serverId $server $creation $usersConnected $channelMention. |
| Role format | string, default **$name** - `$colorHEX`. Replacements: $colorHEX $colorRGB $colorINT $name $id $position. |
| Links use | discord.com / canary.discord.com / ptb.discord.com (default: discord.com). Yapfast's own Copy link rows always give discord.com. Pick canary or ptb to get link rows for it here; profile links always use this. |

## Permissions

- `clipboard.write`: copy text to your clipboard when you click something in it
- `servers.read`: reads server details
- `people.read`: reads people's profiles
- `messages.read`: reads your messages

## What differs from the original

- One Copy row per menu opens a list of what can be copied, instead of a row for each; a click copies it.
- Yapfast already has these, so this port doesn't copy them: Copy text, Copy Message Link and Copy Message ID on a message's menu (menus.rs), Copy link and Copy ID on server, channel and conversation menus and Copy ID on a person's menu (Copy ID needs Settings > Advanced > Developer Mode), and Ctrl+Shift+L copies the open channel's link. It adds only what Yapfast lacks: mentions, names, a message's text as a quote, the profile link, role IDs and mentions, the Custom Formats, and links for canary.discord.com or ptb.discord.com (shown only when you pick one of them; Yapfast's own links are always discord.com).
- Names, a message's text and its author arrive after the list opens and join it.
- Copier's Copy row opens a submenu; a Yapfast menu row can't hold one, so it opens a dialog listing the same kind of plain rows, each with what it copies under its name.
- Copier's Custom Format for people, messages, servers, channels, voice channels and roles is a setting each with its replacements; the Copy dialog has a Custom Format row. Its category format isn't: Yapfast's rooms don't say whether one is a category. A server's $members is empty (Yapfast doesn't know the count) and a user's $discriminator is 0.
- The setting 'Copy a message's text as a quote' is now its own row, Text as a quote (the plain Copy text is Yapfast's own). Toolbar Button is a Copy button on a message's hover bar that copies its raw text (mentions as <@id>, which Yapfast's own Copy text doesn't give); holding Ctrl or Shift for the custom format isn't possible (a click carries no keys), so that is in the Copy dialog.
- Copier's settings panel opens one item at a time with its replacements as chips; here they are rows with the replacements listed under each.
