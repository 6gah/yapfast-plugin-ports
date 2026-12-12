# Block Keywords

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Blocks messages containing specific user-defined keywords, as if the user sending them was blocked. Words can be plain or regular expressions, and the Regex Helper on the plugin's page tests them against a sample. Heads up: a message that is hidden here can still be read by anyone in the conversation, and a pattern that matches too much hides too much. A port of Equicord's BlockKeywords and BetterDiscord's ChatFilter. Similar: Content Warning (covers the words instead of hiding the message).

**Port of** [BlockKeywords](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/blockKeywords) (Equicord, by catcraft, secp192k1, GPL-3.0-or-later); [ChatFilter](https://betterdiscord.app/plugin/ChatFilter) (BetterDiscord, by DevilBro, see the original). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Blocked Words | string. Comma-separated list of words to block |
| Use Regex | Switch, off by default. Use each value as a regular expression when checking message content (advanced) |
| Case Sensitive | Switch, off by default. Whether to use a case sensitive search or not |
| Exact | Switch, on by default. Handle the Word Value as an exact Word and not as part of a Word. Off, a word is also caught inside longer words (apple catches pineapple) |
| Block Own Messages | Switch, on by default. Also hide your own messages that contain a blocked keyword |

## Permissions

- `messages.read`: reads your messages
- `messages.filter`: can hide messages from you

## What differs from the original

- The Regex Helper shows each pattern's result as a badge at the end of its row (Matches, No match or the error); Yapfast has no tinted cards for the original's green, red and grey pattern cards.
- Hiding takes the message's row away with nothing in its place: Yapfast has no collapsed "blocked message, Show Message" row for a plugin to leave. It keeps the message out of your view the way blocking does; it isn't deleted, and other people still see it.
- There is no Ignore Blocked Messages switch: a plugin can't keep messages out of the new messages bar or unread counts, only hide their rows.
- From ChatFilter: Exact (a plain word is caught only as a whole word; off, inside longer words too) and Block Own Messages (on, as ChatFilter's Filters/Blocks your own Messages; Equicord hides your own too). Both apply to every word at once, not word by word as ChatFilter's per-word Case, Exact and Regex.
- Not here from ChatFilter: censoring words with a replacement, replacing a blocked message with ~~BLOCKED~~ instead of hiding it, checking custom statuses, and adding a word from selected text: a plugin can't rewrite a message's text, read custom statuses or see a text selection.

## Notes

- Changes to the word list apply at once; the original needs a restart.
