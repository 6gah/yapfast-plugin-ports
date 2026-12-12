# Sticker Blocker

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Allows you to block stickers from being displayed. It hides the stickers you block, from a sticker's menu or from your servers' stickers on its page, or every sticker but the ones you allow, or every sticker from some people or in some servers. A hidden sticker leaves a picture, a line naming it and Unblock and Show buttons, as you choose. Hiding a sticker hides that message's pictures and files with it. A port of Equicord's StickerBlocker.

**Port of** [StickerBlocker](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/stickerBlocker) (Equicord, by Samwich, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Show Gif | Switch, on by default. Whether to show a snazzy picture where the sticker was |
| Show Message | Switch, off by default. Whether to show a message detailing which id was blocked |
| Show Button | Switch, on by default. Whether to show a button to unblock the sticker, and one to show it once |
| Hide every sticker | Switch, off by default. Except the ones you always show. Off, only blocked stickers and the people and servers you list are hidden. |
| Never hide stickers you send | Switch, on by default |

## Permissions

- `messages.filter`: can hide messages from you
- `messages.read`: reads your messages
- `storage`: keeps its own data
- `servers.read`: reads server details
- `people.read`: reads people's profiles

## What differs from the original

- Hiding a sticker hides that message's pictures and files too: Yapfast hides a message's media together (`hide_media`), so a message that carries a blocked sticker and a picture loses both until you press Show once or unblock it.
- The sticker's menu row is one Hide or show this sticker row, since a plugin's menu rows can't change their words; the expression picker's own menu has no plugin rows in Yapfast.
- Added: hide every sticker except the ones you always show, the stickers of people and of servers you list (from their menus or the page's pickers), a Show once button, and a page to pick blocked stickers from your servers' stickers.
- The blocked list is kept by the plugin and edited on its page, not as a comma-separated text setting.
- The picture is the first frame of the original's cat gif (160 px wide, 20 px round corners), still, as Yapfast draws a plugin's pictures without motion, and the Unblock button always names the sticker.

## Notes

- The blocked-sticker picture is the first frame of Equicord's StickerBlocker blocked.gif (equicord.org/assets/plugins/stickerBlocker/blocked.gif), used under the original's GPL-3.0.
