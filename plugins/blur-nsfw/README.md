# Blur NSFW

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Covers the pictures and videos in age-restricted channels until you click them, as a spoiler is covered. Also any channel you list, every channel, or DMs, as you choose. A port of Vencord's and BetterDiscord's BlurNSFW.

**Port of** [BlurNSFW](https://github.com/Vendicated/Vencord/tree/main/src/plugins/blurNsfw) (Vencord, by Ven, GPL-3.0-or-later); [BlurNSFW](https://betterdiscord.app/plugin/BlurNSFW) (BetterDiscord, by Zerebos, see the original). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Ignored Channels | string. List of channel IDs to not blur attachments in, separated by a space or comma |
| Cover pictures in | Age-restricted channels / Age-restricted + listed / Every channel (default: Age-restricted channels). Age-restricted + listed covers age-restricted channels and the channels listed below. |
| Also these channels | string. Channel IDs, separated by commas. |
| In DMs too | Switch, off by default |
| Your own pictures too | Switch, off by default |

## Permissions

- `messages.filter`: can hide messages from you
- `servers.read`: reads server details

## What differs from the original

- Pictures are covered with Yapfast's spoiler cover and uncovered by a click, not blurred with an amount and uncovered by hovering, so Vencord's Blur Amount and BetterDiscord's Blur Size, Blur Time and Blur When Focused have no match: a plugin can't set the cover's blur, its speed, or keep it on an opened picture.
- Ignored Channels is a list of channels picked by name (with the server's icon) from your sidebar, not typed ids; ids typed into it before still count.
- Added: any channels you list (picked the same way), every channel (Equicord's Blur All Channels), DMs, and whether your own pictures are covered.
- BetterDiscord's Blur Media check row on a channel's menu is a “Blur or unblur media here” row (Yapfast's plugin menu rows have no check mark to show the state): it flips the channel, through Ignored Channels or Also these channels, and a toast says which way it went.
