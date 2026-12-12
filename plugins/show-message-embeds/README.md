# Show Message Embeds

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Adds a message menu row that shows the embeds of the links in a message that have none (a suppressed or never-unfurled link), and one that hides a message's embeds for you. A port of Equicord's ShowMessageEmbeds.

**Port of** [ShowMessageEmbeds](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/equicordplugins/showMessageEmbeds) (Equicord, by Suffocate, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Most links per message | integer, default 10. How many of a message's links without an embed Show embed looks up at once (Discord answers up to ten). |
| Show pictures | Switch, on by default. Draw an embed's picture or thumbnail. Off, an embed is its words only. |
| Remove embed row | Switch, on by default. Keep the Remove embed row in the message menu. It hides the message's embeds, the ones shown here too, for you alone. |
| Say when it fails | Switch, on by default. A toast when Discord gives no embed for a link, or the lookup fails. |

## Permissions

- `messages.read`: reads your messages
- `messages.filter`: can hide messages from you
- `images.web`: shows pictures from the sites it lists
- `net.any`: can send your data to any website
- hosts: `images-ext-1.discordapp.net`, `images-ext-2.discordapp.net`

## What differs from the original

- The original's menu rows sit on the right-clicked link and say Show Embed or Remove Embed by whether that link has an embed. Yapfast's message menu is about the whole message, so Show Embed looks up every link of the message that has no embed (up to the 'Most links per message' setting) and the Remove Embed row shows only on a message that has embeds (the menu's has_embeds test, host-r19) while 'Remove Embed row' is on. needs-host-API: a menu target for a link (the link under the pointer) and a message's embed state in a menu row's `when`.
- The original's second menu, on an attachment's link, is not ported: Yapfast has no menu for it (an attachment's picture menu is the `image` target, which names no link).
- The original adds the embeds into the message and removes them from it. Yapfast does not let a plugin edit a message, so the shown embeds are drawn under the message as Yapfast's own embed card, for you alone, and Remove Embed hides the message's own embeds for you alone (a decoration's hide_embeds) and takes the shown ones away. On a message with no embeds at all it says so (when 'Say when it fails' is on) and hides nothing. Both last until Yapfast closes, as the original's last until Discord reloads.
- The embeds come from discord.unfurl, the call Discord's own client makes before sending a link, so a link Discord cannot unfurl shows nothing and says 'No embeds found'. YouTube, x.com and TikTok links are matched against a message's embeds as the original's normaliseUrl names them. The original also hides the Remove row for a link not in the text; here every message offers it.
- A link Discord gave an embed (video or image) is drawn as the card with its words and its picture or thumbnail; a video is its still, not a player. Pictures are drawn only from Discord's CDN and its two image proxies (images-ext-1 and images-ext-2.discordapp.net), which the manifest lists; any other host is left out.
- Added: 'Most links per message', 'Show pictures', 'Remove Embed row' and 'Say when it fails' (the original has no settings). A lookup is one discord.unfurl call per use of the menu row, never automatic.
- discord.unfurl has Discord's servers open each link as you, so Yapfast checks the links' hosts as it checks the plugin's own requests. The links in a message can be on any site, so the port declares net.any, a powerful permission: it needs Settings > Plugins > Advanced > Allow powerful plugins, a red box ticked at install, and your yes the first time it looks a link up. Without it, Show Embed says the lookup was refused.
