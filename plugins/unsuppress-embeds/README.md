# Unsuppress Embeds

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Adds Unsuppress Embeds and Suppress Embeds to a message's menu: shows the link previews of a message whose embeds were hidden, or hides them again. A port of Vencord's UnsuppressEmbeds.

**Port of** [UnsuppressEmbeds](https://github.com/Vendicated/Vencord/tree/main/src/plugins/unsuppressEmbeds) (Vencord, by rad, HypedDomi, GPL-3.0-or-later); [UnsuppressEmbeds](https://github.com/Equicord/Equicord/tree/main/src/plugins/unsuppressEmbeds) (Equicord, by rad, HypedDomi, GPL-3.0-or-later); [UnsuppressEmbeds](https://github.com/domi-btnr/BetterDiscordStuff/tree/main/UnsuppressEmbeds) (BetterDiscord, by HypedDomi, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Unsuppress Embeds row | Switch, on by default. A row in a message's menu that shows its link previews again. Discord allows it on your own messages, and on others' where you may manage messages. |
| Suppress Embeds row | Switch, on by default. The same row the other way: hide a message's link previews for everyone, as the X on an embed does. |
| Say when it is done | Switch, on by default. A small notice once Discord has changed the message. A refusal is always said. |

## Permissions

- `messages.send`: can send messages as you

## What differs from the original

- Checked against Yapfast: it has no row to hide or show a message's embeds (it only drops the embeds of a message Discord flagged as suppressed, crates/yapfast-discord/src/message.rs:917). Its own 'Show link previews' setting (Settings > Messages) hides previews for you only, so it doesn't replace this.
- The original shows the row only on a message with embeds or with its embeds suppressed, and says 'Suppress' or 'Unsuppress' by that message's flag. A menu row can't read the message, so Yapfast shows two rows, Unsuppress Embeds and Suppress Embeds, each switchable in the settings. Both rows therefore show on every eligible message, even plain text with no link.
- Suppress Embeds shows only on a message that has embeds (the menu's has_embeds test, host-r19). Unsuppress Embeds can't be told from a message with no links at all, so it shows on every message of yours while its switch is on, and a toast says when nothing was suppressed (needs-host-API: a menu test for a message whose embeds are suppressed).
- The original hides the row on your own message when you lack Embed Links. Here the rows show on your own messages and on others' where you hold Manage Messages (the menu row's own condition); Discord has the last word and a refusal is said in a notice.
- Uses the host's messages.suppress_embeds (Discord's SUPPRESS_EMBEDS message flag, the rest of the flags kept) instead of a raw message edit; it needs messages.send.
- Added: 'Say when it is done' (a short notice, on by default; a refusal is always said).
- needs-host-API: a danger tone on a manifest menu row (the original's Suppress row is red; the host paints only its own built-in danger rows that way, so both rows here are plain).
