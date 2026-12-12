# Reverse Image Search

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

A Search row on a picture's, a sticker's, a person's avatar's and a server's menu that looks the picture up on reverse image search engines: Google Lens, Yandex, SauceNAO, IQDB, Bing, TinEye and ImgOps from the start, Google Images, Baidu, Sogou, KarmaDecay, trace.moe and ascii2d to turn on, and any of your own. Pick one from a list, open them all, or go straight to one. Heads up: the engine you open is sent the picture's Discord address, which anyone with it can open until it expires. A port of Vencord's ReverseImageSearch and the search of BetterDiscord's ImageUtilities.

**Port of** [ReverseImageSearch](https://github.com/Vendicated/Vencord/tree/main/src/plugins/reverseImageSearch) (Vencord, by Ven, Nuckyz, GPL-3.0-or-later); [ImageUtilities](https://github.com/mwittrien/BetterDiscordAddons/tree/master/Plugins/ImageUtilities) (BetterDiscord, by DevilBro, see the original). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| What the Search row does | Pick from a list / Open every engine / Open Google Lens / Open Yandex / Open SauceNAO / Open IQDB / Open Bing / Open TinEye / Open ImgOps / Open Google Images / Open Baidu / Open Sogou / Open KarmaDecay / Open trace.moe / Open ascii2d (default: Pick from a list). Show the engines that are on to pick from, open every engine that is on, or go straight to one. |
| Offer All in the list | Switch, on by default. Opens every engine that is on at once, each in its own tab, as Vencord's All does. |
| User Avatars | Switch, on by default. Search avatar on a person's menu, as ImageUtilities' switch. |
| Server Icons | Switch, on by default. Search server icon on a server's menu. |
| Custom Emojis | Switch, on by default. Search emoji on a custom emoji's menu. |
| Google | Switch, on by default. Google Lens. |
| Yandex | Switch, on by default |
| SauceNAO | Switch, on by default. Finds the source of anime art, manga and illustrations. |
| IQDB | Switch, on by default. Searches the anime image boards. |
| Bing | Switch, on by default |
| TinEye | Switch, on by default |
| ImgOps | Switch, on by default. A page of every other tool for the picture: more engines, metadata, editing. |
| Google Images | Switch, off by default. Google's old search by image; Google sends it on to Lens now. |
| Baidu | Switch, off by default |
| Sogou | Switch, off by default |
| KarmaDecay (Reddit) | Switch, off by default. Finds where a picture was posted on Reddit. |
| trace.moe (anime scenes) | Switch, off by default. Finds the anime, episode and moment a screenshot is from. |
| ascii2d | Switch, off by default. An anime and illustration search, good at finding the artist. |
| Engines | A list: Name, Address, On. A name and an address. Write {url} where the picture's address goes, or {raw} for it unencoded; an address with neither gets it on the end. |

## Permissions

- `open.app`: opens other apps
- `messages.read`: reads your messages
- `servers.read`: reads server details
- `people.read`: reads people's profiles

## What differs from the original

- Vencord's row opens a submenu of engines; a Yapfast menu row can't hold one, so the row opens a small list of the engines that are on (or, as you choose, opens them all or goes straight to one).
- Vencord's seven engines are on from the start; ImageUtilities' Google Images, Baidu, Sogou and KarmaDecay, with trace.moe and ascii2d, can be turned on, and you can add engines of your own.
- The row is on a message's pictures, stickers, a reaction's custom emoji (its menu's Search Emoji), a server's icon and a person's avatar (their menu's Search avatar, at its biggest size). ImageUtilities' group icons and stream previews aren't: Yapfast's menus give no picture for them. ImageUtilities' switches for User Avatars, Server Icons and Custom Emojis are here; Group Icons and Stream Previews aren't, as those places aren't.
- ImageUtilities' other parts (zoom, gallery, resizing, image details) are separate features this port doesn't take on.
- Vencord's submenu shows each engine's site icon (DuckDuckGo's .ico favicons); a plugin's picture can't be an .ico, so each row leads with Yapfast's search icon (All with its globe) instead.
