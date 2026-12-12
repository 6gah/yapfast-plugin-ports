# More Stickers

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

A tab of its own in the emoji and sticker picker with sticker and emoji packs from LINE, added by their store link, and packs from MoreStickers files: search, recently used and favourites, and a pick sends the sticker as a picture, or its link. Heads up: the packs and pictures come from LINE's servers, which see your address. A port of Equicord's MoreStickers.

**Port of** [MoreStickers](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/moreStickers.desktop) (Equicord, by Leko, Arjix, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| When you pick a sticker | Send it as a picture / Send its link / Put its link in your message (default: Send it as a picture) |
| Sticker size | Large / Small (default: Large). LINE keeps each sticker at two sizes; Large is what LINE's iPhone app shows. |
| Send animated stickers moving | Switch, on by default. As LINE's animated PNG. Discord may show an animated PNG still, as its first frame. |
| Pack names in | English / Japanese / Korean / Chinese (Traditional) / Chinese (Simplified) / Thai / Indonesian (default: English) |
| Stickers in a row | integer, default 4 |
| Recent stickers kept | integer, default 16 |

## Permissions

- `network`: connects to the sites it lists, and can have Discord open links to them as you
- `images.web`: shows pictures from the sites it lists
- `messages.send`: can send messages as you
- `messages.attach`: sends files it makes with the messages it sends, as you
- `storage`: keeps its own data
- `files.save`: saves files where you choose
- `files.open`: reads files you pick for it
- hosts: `store.line.me`, `stickershop.line-scdn.net`

## What differs from the original

- A pack's stickers come from LINE's own product files on its CDN (and an emoji pack's name from its store page): the store pages are now an app that no longer carries the sticker list the original reads from them. Add from HTML reads which pack a pasted store page is about and adds it from the CDN, whose files aren't region-locked (what pasting HTML worked around).
- Animated stickers are sent as LINE's animated PNG, which Discord may show still; the original turns them into GIFs with FFmpeg and shrinks still ones to 160 px. There is no FFmpeg here, so the size setting picks LINE's own smaller copy instead.
- What a pick does is a setting (send the picture, send its link, put its link in your message) instead of Shift and Ctrl clicks. Prompt to upload isn't possible: a plugin can't put a file among the composer's attachments, only text, and a plugin's send isn't a reply to the message you are replying to.
- The packs are tiles across the top of the tab rather than a sidebar, with Recent and ★ favourites; the tab is named after the plugin. Each tile has a short name under its picture (Yapfast's tiles do), so one whose picture hasn't loaded still shows: a pack's name cut to one line, and a LINE sticker, which has only a number, named by its pack.
- Packs from files are read; a sticker whose picture is on a site other than LINE's (such as a self-hosted MoreStickersConverter) shows its name instead and is sent as its link, since a plugin reaches only the hosts its manifest lists. Dynamic packs, which refresh from any address with their own headers, aren't here for the same reason.
- When fetching a sticker takes longer than a click lasts, a toast to click sends it, since Yapfast sends only behind a click of yours. Migrate from v1 has nothing to migrate here.
- Added: favourites, pack names in your language, a bare pack id as well as a link, stickers per row and how many recent ones are kept.
- Stickers Management's 96 px pack tiles show Equicord's red delete button only while pointed at; here the trash button sits under each tile. The picker's bottom inspector (the pointed-at sticker large, with its name and pack) isn't drawn: a plugin's picker gets no hover.

## Notes

- Packs and pictures are fetched from LINE's servers (store.line.me and stickershop.line-scdn.net), which see your IP address.
