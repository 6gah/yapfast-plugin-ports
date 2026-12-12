# Content Warning

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Allows you to specify certain trigger words that will be covered by default. Clicking on the covered content will reveal it. Words can be plain words or regular expressions, whole words or inside them, with or without matching case. It can cover the whole message instead, cover its pictures too, and say under the text that something was covered. Works everywhere except the servers and channels you pick, or only in those. A port of Equicord's ContentWarning. Similar: Block Keywords (hides the message instead of covering the words).

**Port of** [ContentWarning](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/contentWarning) (Equicord, by camila314, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Flagged words | A list: Word |
| Treat each as a regular expression | Switch, off by default. Advanced. Off, each is matched as it is written. |
| Whole words only | Switch, off by default. Off, a word is covered inside longer words too, as the original does. |
| Match case | Switch, off by default |
| What is covered | Only the trigger words / The whole message's text (default: Only the trigger words). Covered text shows when you click it. |
| Line under the message | Content warning / Warning with the words / None (default: Content warning). Warning with the words names the matched words in the notice. |
| Cover its pictures too | Switch, on by default. A message with a trigger word has its pictures blurred until clicked. |
| Cover your own messages too | Switch, on by default |

## Permissions

- `messages.read`: reads your messages
- `messages.filter`: can hide messages from you
- `storage`: keeps its own data
- `servers.read`: reads server details

## What differs from the original

- The original blurs the whole message until it is hovered or clicked. Here the trigger words are covered as spoilers are, each until it is clicked; Yapfast's covers have no reveal on hover, so the original's hover-or-click setting has no match and a click is always what shows them.
- "The whole message's text" covers every plain run of the text instead: links, mentions, custom emoji and code blocks are never covered by a plugin, and a message cut into more than 16 runs (by markdown, links and mentions) keeps the rest uncovered. Each covered piece opens on its own click.
- A covered word is covered every place the message says it, inside longer words too, even with Whole words only, because a cover names words and not their place.
- Added: regular expressions, whole words, matching case (the original matched exactly as typed), covering the message's pictures, a line under the message saying something was covered (optionally naming the words), leaving your own messages alone, servers and channels picked from the sidebar as a blocklist or an allowlist, and a tester on the plugin's page.
- Flagged Words is Yapfast's list editor (a row per word, with Add and Remove) rather than the original's column of text fields that always ends in an empty one.
- The page puts the original's Flagged Words first, then the port's rows in two sections (Matching, What is covered), then where it works and the tester.
