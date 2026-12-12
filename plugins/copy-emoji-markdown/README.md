# Copy Emoji Markdown

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Copies an emoji as the text Discord writes for it, such as <:blobcatcozy:1026533070955872337>, from a reaction's right-click or a message's menu (which lists every emoji in the message). It can copy the emoji's picture link, ID or :name: instead, and a standard emoji as the character or as its :name:. A port of Vencord's CopyEmojiMarkdown.

**Port of** [CopyEmojiMarkdown](https://github.com/Vendicated/Vencord/tree/main/src/plugins/copyEmojiMarkdown) (Vencord, by HappyEnderman, Vishnya, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Copy Unicode | Switch, on by default. Copy the raw unicode character instead of :name: for default emojis |
| What to copy for a custom emoji | Markdown, <:name:id> / Its picture's link / Its ID / Its name, :name: (default: Markdown, <:name:id>) |
| Picture size in the link | 16 / 32 / 48 / 64 / 96 / 128 / 256 / 512 / 1024 / 2048 / 4096 (default: 48) |
| List standard emoji from a message too | Switch, on by default. Off, a message's menu row lists only its custom emoji. |
| When a message has several emoji | Show them to pick from / Copy all, one by one (default: Show them to pick from). Copy all, one by one copies every emoji after another. |
| Say what was copied | Switch, on by default |

## Permissions

- `clipboard.write`: copy text to your clipboard when you click something in it
- `servers.read`: reads server details
- `messages.read`: reads your messages

## What differs from the original

- Vencord's row is on the emoji picker's menu, which Yapfast doesn't give plugins; this one is on a reaction's right-click and on a message's menu, which lists the emoji in the message's text.
- Added: copy a custom emoji's picture link (with a size), its ID or its :name: instead of the markdown; copy every emoji of a message at once; a toast saying what was copied.

## Notes

- Standard emoji names are Discord's, from Yapfast's own table (emojibase-data, MIT) over the emojis crate's GitHub shortcodes (MIT or Apache-2.0; Unicode-3.0).
