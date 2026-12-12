# GIF Provider Switcher

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

A GIFs tab in the emoji and sticker picker that searches Tenor or Giphy, with trending GIFs when the search is empty, and sends the GIF you pick. It uses the original's own access to both, so it needs no key. Heads up: what you search for is sent to Tenor or Giphy. A port of Vencord's GifProviderSwitcher.

**Port of** [GifProviderSwitcher](https://github.com/Vendicated/Vencord/tree/main/src/plugins/gifProviderSwitcher) (Vencord, by Lunascape, Ven, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Provider | Tenor / Giphy / Klipy (default: Tenor). The provider to use. You can also change this directly in the GIF picker |
| Several providers | Switch, off by default. Search Tenor and Giphy together and show both their GIFs, as Equicord's Providers select with both picked. |
| When you pick a GIF | Send it at once / Add to my message (default: Send it at once) |
| GIFs shown | integer, default 12 |
| Content rating | Any / G / PG / PG-13 / R (default: Any). Giphy's rating, and Tenor's closest filter. The original asks for no rating at all. |

## Permissions

- `network`: connects to the sites it lists, and can have Discord open links to them as you
- `images.web`: shows pictures from the sites it lists
- `messages.send`: can send messages as you
- `storage`: keeps its own data
- `servers.read`: reads server details
- hosts: `api.giphy.com`, `media.giphy.com`, `i.giphy.com`, `media0.giphy.com`, `media1.giphy.com`, `media2.giphy.com`, `media3.giphy.com`, `media4.giphy.com`, `media.tenor.com`, `c.tenor.com`, `api.tenor.com`, `media1.tenor.com`

## What differs from the original

- A plugin can't change the provider behind Yapfast's own GIF picker, so this is a GIFs tab of the picker of its own.
- It asks Tenor's v1 API and Giphy's API with the original's own keys (Vencord's tenor.ts and giphy.ts), and Tenor's registershare when a GIF is picked, as the original does. Previews are the still pictures the providers send with each GIF (as the original's `preview`), from the providers' hosts, which the manifest lists: the tab draws a picture's first frame only, and a still is a few KB where an animated rendition can pass the 752 KiB a plugin's picture may be.
- A picked GIF is sent at once, as in Discord's picker; 'Add to my message' is a choice (Shift and a pick does it there). Content rating is an extra and starts at Any: the original asks for no rating.
- Discord's picker searches as you type; this tab searches on Enter or its search button, beside the field and Vencord's Provider select (needs-host-API: a change event on the tab's field). It does not show Tenor's or Giphy's category tiles or search suggestions. Klipy (Discord's own provider) is in the select: picked, the tab points to Yapfast's own GIF tab, as Vencord leaves Discord's picker alone. Several providers (Equicord's multi-select) is a switch that searches Tenor and Giphy together.

## Notes

- Your searches and your key go to the provider you choose.
