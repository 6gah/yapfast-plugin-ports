# Picker: GIFs and Stickers

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Picking a GIF or a sticker puts its link in the message box instead of sending it at once, and the GIF tab opens on your favourites. Each of the three has its own switch. Another plugin that also sets one of these wins that one. A port of Vencord's GifPaste, StickerPaste and BetterGifPicker (and Equicord's copies).

**Port of** [GifPaste](https://github.com/Vendicated/Vencord/tree/ff5810de5ac334c912321d7528d6d923d28c2db5/src/plugins/gifPaste) (Vencord, by Ven, GPL-3.0-or-later); [StickerPaste](https://github.com/Vendicated/Vencord/tree/ff5810de5ac334c912321d7528d6d923d28c2db5/src/plugins/stickerPaste) (Vencord, by ImBanana, GPL-3.0-or-later); [BetterGifPicker](https://github.com/Vendicated/Vencord/tree/ff5810de5ac334c912321d7528d6d923d28c2db5/src/plugins/betterGifPicker) (Vencord, by Samwich, GPL-3.0-or-later); [GifPaste](https://github.com/Equicord/Equicord/tree/main/src/plugins/gifPaste) (Equicord, by Ven, GPL-3.0-or-later); [StickerPaste](https://github.com/Equicord/Equicord/tree/main/src/plugins/stickerPaste) (Equicord, by ImBanana, GPL-3.0-or-later); [BetterGifPicker](https://github.com/Equicord/Equicord/tree/main/src/plugins/betterGifPicker) (Equicord, by Samwich, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| When you pick a GIF | Link in message box / Send it at once (default: Link in message box). GifPaste. Yapfast sends a GIF at once, and puts its link in the message box when you hold Shift. |
| When you pick a sticker | Link in message box / Send it at once (default: Link in message box). Like StickerPaste, but not the same: the box gets the sticker's picture link, not the sticker itself, so it posts a picture and animated stickers do not animate. |
| The GIF tab opens on | Your favourites / Trending (default: Your favourites). BetterGifPicker. What shows before you search. |

## Permissions

- `ui.modify`: can change Yapfast's interface

## What differs from the original

- Already in Yapfast: holding Shift while you click a GIF puts its link in the message box (crates/yapfast-iced/src/picker/gifs.rs:4, 322; docs/chat-ui.md:241-326). A plain click still sends, and stickers always send at once; there is no setting for either. This plugin makes the link the default for GIFs and stickers, with a choice per kind.
- Needs the host's picker option (ui.picker_options with ui.modify, interface.md:657-670). When another plugin already set the same field, that plugin wins it; this one then does nothing for that field.
- Differs from StickerPaste: the original stages the real sticker in the message box, and it is sent as a sticker with your message. This port puts the sticker's picture link (media.discordapp.net/stickers/<id>.webp) in the box, so it posts a picture, and an animated (APNG) or Lottie sticker does not animate. needs-host-API: ui.picker_options sticker_pick "attach" (stage a picked sticker in the composer, sent as sticker_ids).
- The GIF tab opens on your favourites (BetterGifPicker) when nothing is searched.
- Added: each of the three behaviours is its own select, so a GIF can go in the box while stickers send, and every choice can go back to Yapfast's own way. A choice that is Yapfast's own way is not claimed, so it leaves the field to other plugins.

## Notes

- Vencord's and Equicord's copies are the same code (Equicord's BetterGifPicker only differs in 'favorite' spelling). BetterDiscord's SendStickersAsLinks is not part of this port.
