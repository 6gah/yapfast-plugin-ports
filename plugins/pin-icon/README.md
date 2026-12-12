# Pin Icon

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Puts a pin on pinned messages, after the author's name or on a small card under the message: the pin, another icon or words of your own, in the tone and with the tooltip you choose. Everywhere except the servers and channels you pick, or only in those. It never reads what messages say. A port of Equicord's PinIcon.

**Port of** [PinIcon](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/pinIcon) (Equicord, by iamme, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| The pin | Pin icon / 📌 Pushpin / 📍 Round pin / 📎 Paperclip / ⭐ Star / PINNED / Pinned / Words of your own (default: Pin icon) |
| Your own | string. Up to 24 characters, an emoji or a word. |
| Where it goes | After the author's name / A small card under the message (default: After the author's name) |
| Its tone | Muted / Accent / Normal / Green / Yellow (default: Muted). Muted by default, as the original's small grey pin. |
| Its tooltip | string, default Pinned message. Shown when the pointer rests on it; empty for none. |
| On your own messages too | Switch, on by default |

## Permissions

- `storage`: keeps its own data
- `servers.read`: reads server details

## What differs from the original

- The original draws a pin icon in the top right corner of a pinned message. A plugin can't draw in a message's corner, so the pin is a small badge after the author's name (or a small card under the message), drawn in Yapfast's own style and saying which plugin put it there on hover.
- A pinned message that isn't the first of its group shows no author line, so it carries no badge there; choose the card to mark every pinned message.
- BetterDiscord's PinnedMessageIcons also tints a pinned message's background (Pinned Message Background, on by default); a plugin can't tint a message row in Yapfast, so that isn't offered.
- The original has no settings. Added: the pin or another icon or words of your own, where it goes, its tone and tooltip, leaving your own messages unmarked, and servers and channels picked from the sidebar as a blocklist or an allowlist.
