# Fake Nitro

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Shows fake emoji and sticker links as real emoji and stickers (the receiving side; sending them waits on the host). A port of Vencord's FakeNitro.

**Port of** [FakeNitro](https://github.com/Vendicated/Vencord/tree/ff5810de5ac334c912321d7528d6d923d28c2db5/src/plugins/fakeNitro) (Vencord, by Arjix, D3SOX, Ven, fawn, captain, Nuckyz, AutumnVN, sadan, GPL-3.0-or-later); [FakeNitro](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/plugins/fakeNitro) (Equicord, by Arjix, D3SOX, Ven, fawn, captain, Nuckyz, AutumnVN, sadan, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Fake emojis and stickers you receive | heading |
| Transform fake emojis | Switch, on by default. Whether to transform fake emojis into real ones |
| Transform fake stickers | Switch, on by default. Whether to transform fake stickers into real ones |
| Transform compound sentences | Switch, off by default. Whether to transform fake stickers and emojis in compound sentences (sentences with more content than just the fake emoji or sticker link) |
| Sending (waits for a newer Yapfast) | heading |
| Enable emoji bypass | Switch, on by default. Allows sending fake emojis (also bypasses missing permission to use custom emojis) |
| Emoji size | 16px / 32px / 48px / 56px / 64px / 96px / 128px / 160px / 256px / 512px / 1024px (default: 48px). Size of the emojis when sending |
| Enable sticker bypass | Switch, on by default. Allows sending fake stickers (also bypasses missing permission to use stickers) |
| Sticker size | 16px / 32px / 48px / 56px / 64px / 96px / 128px / 160px / 256px / 512px / 1024px (default: 160px). Size of the stickers when sending |
| Use hyperlinks for emojis | Switch, on by default. Whether to use hyperlinks when sending fake emojis |
| Use hyperlinks for stickers | Switch, on by default. Whether to use hyperlinks when sending fake stickers |
| Hyperlink text | string, default {{NAME}}. What text the hyperlink should use. {{NAME}} will be replaced with the emoji/sticker name. |
| Disable embed permission check | Switch, off by default. Whether to disable the embed permission check when sending fake emojis and stickers |

## Permissions

- `messages.read`: reads your messages
- `messages.filter`: can hide messages from you
- `messages.intercept`: can change what you send

## What differs from the original

- Receiving matches the original: the same regexes (/emojis/<id>.(png|webp|gif), /stickers/<id>.), animated for .gif or animated=true, the name from the link's name= (FakeNitroEmoji when it has none), and the same compound-sentence rule (only a message that is just the link, or one [text](link), unless Transform compound sentences is on). It uses the host's decoration replace (the link shown as <:name:id>, drawn as Yapfast's own custom emoji, large when alone), hide_links (the emoji link's picture hidden) and sticker_links (the sticker link's picture shown as Yapfast's own sticker), added for this port on host branch fakenitro-host.
- The original names an emoji or sticker from Discord's emoji and sticker stores before the link's name=; here only the link's name= is read (decorations get 16 ms, too little to look up every server's emoji).
- A fake sticker is the link's own picture shown as a sticker, so a message whose link Discord made no preview for (no embed permission, or the preview not come yet) shows nothing for it; the original draws the sticker from its id.
- Fake animated stickers sent as GIF attachments (/attachments/.../<id>.gif) are not recognised: the original checks the id against Discord's sticker store, which a plugin has no fast lookup of.
- The original's notice in the emoji and sticker popouts (This is a FakeNitro emoji...) is not shown: Yapfast's emoji and sticker cards have no plugin text.
- Sending is NOT working yet: Yapfast greys out emoji and stickers the account can't use and gives a plugin no way to pick them, and the message_pre_send draft doesn't say which custom emoji are locked. The settings (emoji and sticker bypass, sizes, Equicord's per-kind hyperlinks, hyperlink text, embed permission check) are kept, and the links are built as the original builds them (emoji_link, sticker_link, written, swap_emoji in src/lib.rs, unit-tested), waiting for a host option to pick locked items and a locked_emoji list in the draft. Animated (APNG) stickers would also need converting to GIF, which the original does with a canvas.
- Stream quality: not a setting here. Yapfast's Go Live already offers 480p to 1440p, Source and 15/30/60 fps with no Nitro check (crates/yapfast-iced/src/call/popups/share.rs), so there is nothing to unlock; Discord's servers may still limit what a non-Nitro stream carries.
- Nitro client themes, custom app icons and soundboard sounds: Yapfast doesn't use Discord's client themes (its own themes are free for everyone), has no Nitro app icons, and its soundboard is not gated by this port.
- Settings: Equicord's separate emoji and sticker hyperlink switches are used in place of Vencord's single Use hyperlinks.
