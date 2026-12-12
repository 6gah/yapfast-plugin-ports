# Message Link Embeds

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Under a message that links to another Discord message, shows who wrote the linked one and what it says, with a button to jump to it. A port of Vencord's MessageLinkEmbeds. Similar: Message Link Tooltip.

**Port of** [MessageLinkEmbeds](https://github.com/Vendicated/Vencord/tree/main/src/plugins/messageLinkEmbeds) (Vencord, by TheSun, Ven, RyanCaoDev, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Automod embeds | Always / Prefer / Never (default: Never). Use automod embeds instead of rich embeds (smaller but less info). Prefer uses rich embeds when some content can't be shown. |
| List mode | Blacklist / Whitelist (default: Blacklist). Whether to use the servers, channels and users listed below as a blacklist or a whitelist |
| Most previews under one message | integer, default 2 |
| Characters of the linked message shown | integer, default 300 |
| Show who wrote it | Switch, on by default |
| Show a Jump to message button | Switch, off by default |
| Preview links in your own messages | Switch, on by default |

## Permissions

- `messages.read`: reads your messages
- `servers.read`: reads server details
- `people.read`: reads people's profiles
- `storage`: keeps its own data

## What differs from the original

- No attachments or embeds in the preview: a plugin gets a message's text. So Prefer automod embeds is the same as Always here: everything the preview shows fits the automod look (the channel line, then the author's name and the words, without the avatar row).
- A link to another channel's message is fetched from Discord, then drawn as soon as it arrives.
- The preview is a card: "Server - #channel" with the server's icon, then the author's avatar and name over the text, as Vencord's embed lays them out, without the message's time.
- The original's Message background color (the linked message on its own darker ground inside the embed) isn't offered: a plugin's card can't hold a second ground.
- The ID list is three pickers instead of typed IDs: servers and channels of the linked message (by name, with icons, from the sidebar) and users who post the link (by name, with avatars); List mode makes them a blacklist or a whitelist, as the original's. The Clear the linked message cache button is on the page.
- Added: how many previews and characters, the author or not, a Jump to message button (off by default), and links in your own messages. The settings are grouped under Previews, Lists and Cache.
