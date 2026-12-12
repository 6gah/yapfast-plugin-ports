# DeArrow

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Shows the crowd-sourced DeArrow title and thumbnail under messages that link to a YouTube video, in place of the clickbait ones. A port of Vencord's Dearrow.

**Port of** [Dearrow](https://github.com/Vendicated/Vencord/tree/main/src/plugins/dearrow) (Vencord, by Ven, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Hide button | Switch, off by default. Hides the Dearrow button from YouTube embeds |
| Replace elements | Everything / Titles / Thumbnails (default: Everything). Choose which elements of the embed will be replaced |
| Dearrow by default | Switch, on by default. Dearrow videos automatically |
| Most videos under one message | integer, default 2. Not in Vencord: an embed there is one video each. |
| Also under my own messages | Switch, on by default. Not in Vencord, which dearrows every embed. |

## Permissions

- `messages.read`: reads your messages
- `network`: connects to the sites it lists, and can have Discord open links to them as you
- `storage`: keeps its own data
- `images.web`: shows pictures from the sites it lists
- hosts: `sponsor.ajay.app`, `dearrow-thumb.ajay.app`

## What differs from the original

- Vencord swaps the title and picture inside the YouTube embed. A plugin can’t change an embed in Yapfast, so the DeArrow title and thumbnail are drawn in a card under the message and the embed above it stays as it is.
- Asks sponsor.ajay.app (DeArrow’s own service) for each video once and keeps the answer on this computer; a video nobody has voted on gets no card.
- The card appears a moment after the message, once the answer is in.
- Vencord's Dearrow button is its 24 px logo at the embed's top right, grey when off; here the same logo sits at the top right of the card, with Vencord's tooltips.
- The card is drawn like Discord's YouTube embed (YouTube line, title in the link colour, thumbnail) but without the embed's red side bar and the channel's name, which DeArrow doesn't give, and Yapfast draws it up to 520 px wide where an embed is 432.

## Notes

- Each YouTube link seen in a message you read is sent to sponsor.ajay.app as a video id, which tells that service you looked at the video.
