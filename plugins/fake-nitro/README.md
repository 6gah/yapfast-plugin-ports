# Fake Nitro

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Lets you pick emoji and stickers you can't use and sends them as links, and shows fake emoji and sticker links as real emoji and stickers. A port of Vencord's FakeNitro.

**Port of** [FakeNitro](https://github.com/Vendicated/Vencord/tree/ff5810de5ac334c912321d7528d6d923d28c2db5/src/plugins/fakeNitro) (Vencord, by Arjix, D3SOX, Ven, fawn, captain, Nuckyz, AutumnVN, sadan, GPL-3.0-or-later); [FakeNitro](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/plugins/fakeNitro) (Equicord, by Arjix, D3SOX, Ven, fawn, captain, Nuckyz, AutumnVN, sadan, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Fake emojis and stickers you receive | heading |
| Transform fake emojis | Switch, on by default. Whether to transform fake emojis into real ones |
| Transform fake stickers | Switch, on by default. Whether to transform fake stickers into real ones |
| Transform compound sentences | Switch, off by default. Whether to transform fake stickers and emojis in compound sentences (sentences with more content than just the fake emoji or sticker link) |
| Sending | heading |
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
- `messages.send`: can send messages as you
- `messages.attach`: sends files it makes with the messages it sends, as you
- `media.read`: reads attachments and pictures

## What differs from the original

- Receiving matches the original: the same regexes (/emojis/<id>.(png|webp|gif), /stickers/<id>.), animated for .gif or animated=true, the name from the link's name= (FakeNitroEmoji when it has none), and the same compound-sentence rule (only a message that is just the link, or one [text](link), unless Transform compound sentences is on). It uses the host's decoration replace (the link shown as <:name:id>, drawn as Yapfast's own custom emoji, large when alone), hide_links (the emoji link's picture hidden) and sticker_links (the sticker link's picture shown as Yapfast's own sticker), added for this port on host branch fakenitro-host.
- The original names an emoji or sticker from Discord's emoji and sticker stores before the link's name=; here only the link's name= is read (decorations get 16 ms, too little to look up every server's emoji).
- A fake sticker is the link's own picture shown as a sticker, so a message whose link Discord made no preview for (no embed permission, or the preview not come yet) shows nothing for it; the original draws the sticker from its id.
- Fake animated stickers sent as GIF attachments (/attachments/.../<id>.gif) are not recognised: the original checks the id against Discord's sticker store, which a plugin has no fast lookup of.
- The original's notice in the emoji and sticker popouts (This is a FakeNitro emoji...) is not shown: Yapfast's emoji and sticker cards have no plugin text.
- Sending works as the original's: emoji and stickers this account can't use are offered in the composer's emoji picker, the edit box's, the : suggestions and the sticker picker as any other (Yapfast's picker option locked_emoji / locked_stickers, added for this port, so it needs a Yapfast build that has them), and on send each one becomes its link: https://cdn.discordapp.com/emojis/<id>.<webp|gif>?size=<Emoji size>&name=<name>&lossless=true and https://media.discordapp.net/stickers/<id>.<png|gif>?size=<Sticker size>&name=<name>&lossless=true, as [{{NAME}}](link) with hyperlinks on, a space either side where a word touches it (getWordBoundary). Edits do the same to their emoji. Reactions, status and poll emoji keep Discord's rule, as the original bypasses only the chat and sticker-related intentions.
- Which emoji count as locked is Yapfast's rule: one Discord marks unavailable, an animated one without Nitro, or another server's without Nitro or without Use External Emojis in the channel. The original also bypasses role-subscription emoji the account lacks the role for; Yapfast's emoji list carries no roles, so those are sent as they are and Discord refuses them.
- Yapfast sends a sticker as its own message, without the composer's text, so a locked sticker goes as its link alone (a reply kept); the original adds the link after whatever was typed. Its Nitro check is Yapfast's (any Nitro, own server or Use External Stickers), where the original asks for premium type 2.
- Without Embed Links (and Disable embed permission check off) the original's Hold on! question opens, with Cancel, Send Anyway and Don't show again (which turns the setting on). The message waits by being stopped (the plugin's on_failure is block, which a stop needs), then Send Anyway sends the changed text with messages.send: a reply loses its reply there, as messages.send has none. An edit can't be saved from the dialog (its draft names no message), so Send Anyway lets the next Enter on the same text through.
- on_failure block also means that if the plugin crashes or answers later than Yapfast's 25 ms hook limit, the message is held back rather than sent unchanged; turn the plugin off if that happens.
- Animated (APNG) stickers become a GIF as the original's canvas makes them: the sticker fetched at Sticker size, every frame drawn with APNG's blend and dispose onto a Sticker size square (scaled to fit from the top left), and written as a looping GIF with each frame's delay and transparency. The palette is the gif crate's NeuQuant per frame in place of gifenc's quantize, so colours can differ slightly. Discord's upload dialog is the plugin's own (Upload or Cancel, no message text or spoiler), and a GIF past one plugin call (about 770 KB) can't be sent: a technical limit of the pipe. Without Attach Files the original's notice shows instead.
- The bypass switches apply at once; the original needs a restart.
- Stream quality: not a setting here. Yapfast's Go Live already offers 480p to 1440p, Source and 15/30/60 fps with no Nitro check (crates/yapfast-iced/src/call/popups/share.rs), so there is nothing to unlock; Discord's servers may still limit what a non-Nitro stream carries.
- Nitro client themes, custom app icons and soundboard sounds: Yapfast doesn't use Discord's client themes (its own themes are free for everyone), has no Nitro app icons, and its soundboard is not gated by this port.
- Settings: Equicord's separate emoji and sticker hyperlink switches are used in place of Vencord's single Use hyperlinks.
