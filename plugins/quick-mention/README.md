# Quick Mention

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

A Mention button on every message's hover bar that puts the author's mention in your composer, and optionally starts a reply to the message as well. A port of Vencord's QuickMention.

**Port of** [QuickMention](https://github.com/Vendicated/Vencord/tree/main/src/plugins/quickMention) (Vencord, by kemo, GPL-3.0-or-later); [QuickMention](https://betterdiscord.app/plugin/QuickMention) (BetterDiscord, see the original). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Show the hover bar button | Switch, on by default |
| Insert | A mention (pings them) / Their name as plain text / Mention and quote (default: A mention (pings them)). Mention and quote writes a mention of the author and a quote of the message. |
| Also start a reply to the message | Switch, off by default |
| Add a space after it | Switch, on by default |
| Do nothing on your own messages | Switch, on by default |

## Permissions

- `messages.read`: reads your messages
- `servers.read`: reads server details

## What differs from the original

- Added: insert the plain name instead of a ping, a mention with a quote of the message, start a reply too, and a message-menu row.
- The quote format starts on its own line: when your draft already has text, a line break goes before the quote.
