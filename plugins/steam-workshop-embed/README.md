# Steam Workshop Embed

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Draws a card under a message for each Steam Workshop item it links to, from the embed the original's own service (doggybootsy.com) answers for it: its name, author, description, counts, tags and picture. A port of BetterDiscord's Steam Workshop Embed.

**Port of** [Steam Workshop Embed](https://github.com/doggybootsy/BDPlugins/tree/71d18a13c4c99d32db754445f3a36ed68b52c39f/SteamWorkshopEmbedder) (BetterDiscord, by doggybootsy, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Most items under one message | integer, default 10. The original stops at ten embeds on a message. |
| Under your own messages too | Switch, on by default |
| Also steam:// links | Switch, on by default. A link written as <steam://url/CommunityFilePage/123>. |
| Hide Discord's own preview of the link | Switch, off by default. Discord unfurls some of these links itself, so the item can show twice. This hides every link preview of a message that has a card, for you alone. |
| URL | string, default https://doggybootsy.com/api/v1/plugins/SteamWorkshopEmbedder/%c. The URL that gets requested to get the embed. %c will be replaced with the workshop code. The address has to be on doggybootsy.com, the host this plugin is allowed to ask. |
| Show the author | Switch, on by default |
| Show its counts and tags | Switch, on by default. The embed's fields: Subscriptions, Favorites, Followers and Tags. |
| Show when it was last updated | Switch, on by default |
| Show the item's picture | Switch, on by default |
| Show its description | Switch, on by default |
| Characters of the description | integer, default 4096 |
| An Open in Steam button | Switch, off by default. Hands the item to the Steam app through its steam:// address, after Yapfast asks. |
| Keep an item for (minutes) | integer, default 30. Each item costs one request to the service, then none until this has passed. The original keeps it 30 minutes. |

## Permissions

- `messages.read`: reads your messages
- `messages.filter`: can hide messages from you
- `network`: connects to the sites it lists, and can have Discord open links to them as you
- `images.web`: shows pictures from the sites it lists
- `open.app`: opens other apps
- hosts: `doggybootsy.com`, `images.steamusercontent.com`

## What differs from the original

- Like the original, each item is asked of the author's web service (doggybootsy.com/api/v1/plugins/SteamWorkshopEmbedder/%c) and its Discord embed is shown; the URL is a setting with the same default and %c. The address can only be on doggybootsy.com, since Yapfast lets a plugin talk only to the hosts its manifest names. needs-host-API: an address the person types as a network host.
- A plugin can't add to a message's own embeds in Yapfast, so the item is drawn as Yapfast's embed card under the message, for you alone. It appears a moment after the message, once the service has answered, and not at all for an item it has no embed for.
- Like the original, a link in code, a link in <angle brackets> (the author's own no-preview mark) and the same item twice are skipped, and at most ten items show under a message (Most items, up to ten). The original's steam://url/CommunityFilePage/<id> support never matched anything in its code (it checks a path the address doesn't have); here a <steam://...> link does show a card, and Also steam:// links turns that off.
- Added: Hide Discord's own preview of the link (off by default, like the original, which shows both). It hides every link preview of a message that has a card, since a plugin can't hide just one.
- Each item is asked once and kept for 30 minutes (Keep an item for), as the original keeps it; a failed request is tried again after a second, as the original does. At most six items are being asked at a time.
- The embed's author icon is not drawn (only its name), and the footer's date is written 2026-11-28 where Discord writes it in your language's style. The title opens the item's page in your browser, after Yapfast asks, as the embed's title link does.
- Added: the www.steamcommunity.com spelling and /filedetails without the trailing slash are accepted, and the card's author, counts and tags, footer, picture and description length are settings, with an Open in Steam button (steam://, off).

## Notes

- Each workshop item shown in a message you read is requested from steamcommunity.com once per half hour, which tells Steam you looked at the item.
