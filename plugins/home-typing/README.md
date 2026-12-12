# Home Typing

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Changes the home button to a typing indicator while someone in your DMs is typing: its icon changes, with an optional count badge and a tooltip saying who. Choose the icon, how long a typist counts, and people to ignore. A port of Equicord's HomeTyping.

**Port of** [HomeTyping](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/equicordplugins/homeTyping) (Equicord, by Samwich, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Home button icon while typing | Speech bubble / Pencil / Smile / Sparkles / Bell / At sign / Keep the logo (default: Speech bubble). Replaces the Yapfast logo until nobody is typing. "Logo" keeps the logo and only adds the badge and tooltip. |
| Count badge | Switch, off by default. A badge with how many people are typing. |
| Say who is typing | Switch, on by default. The home button's tooltip names them. |
| Keep a typist for (seconds) | slider, default 10. Discord never says someone stopped, so a person counts this long after their last keystroke, or until their message arrives. Discord's own is about 10. |
| Ignore these people | person. Their typing never marks the home button. |

## Permissions

- `messages.read`: reads your messages
- `ui.modify`: can change Yapfast's interface

## What differs from the original

- Yapfast already shows Discord's typing dots on a DM's own row in the sidebar (crates/yapfast-iced/src/sidebar/dms.rs) and a typing strip above the composer; only the Home button had no indicator, so this port adds just that.
- The original swaps the Home button's logo for Discord's three animated dots. Yapfast's home mark takes one of its own icons instead, so the logo is replaced by an icon you choose (speech bubble by default) while someone types; the dots themselves can't be drawn there. needs-host-API: an animated or custom glyph for ui.mark_place place=home.
- Discord says when someone starts typing, never when they stop, so a person counts for a hold time (10 seconds by default, 3 to 30) after their last keystroke, or until their message arrives; the original reads Discord's own typing store, which expires the same way.
- The typing event covers every conversation the account can read; the plugin keeps only DMs and group DMs (the original's private channels) and never your own typing.
- Added: a count badge, a tooltip naming who is typing, a choice of icon (or keep the logo), the hold time, and people to ignore. The original has no settings.
- Cost: one wake per typing or message event, and a one-second timer only while someone is typing.
