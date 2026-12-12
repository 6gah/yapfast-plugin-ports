# Markdown Tables

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Renders GitHub-style markdown tables found in messages: as a real table under the message (the pipes text taken away), or as aligned columns in place. A port of Equicord's MarkdownTables.

**Port of** [MarkdownTables](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/markdownTables) (Equicord, by yafyx, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Draw tables as | A table under the message / Aligned text in place (default: A table under the message). A table under the message, or aligned columns where the table was. |
| Hide toggle | Switch, on by default. Hide the Table/Raw toggle and always show rendered tables. |
| Take the table's own text away | Switch, on by default. The pipes and dashes are not shown above the table; Raw shows them again. |
| Draw tables in your own messages too | Switch, on by default |
| Most tables in one message | integer, default 8 |
| Most rows drawn in a table | integer, default 20 |
| Show bold, italic and code in cells | Switch, on by default |
| Longest cell in aligned text | integer, default 40. Longer cells are cut short with an ellipsis. |

## Permissions

- `messages.read`: reads your messages
- `messages.filter`: can hide messages from you

## What differs from the original

- Yapfast draws a message's words itself, and a plugin can only show words as other words (a decoration's replace). So the table is not drawn where it stood: by default its pipes text is shown as nothing and a Yapfast table widget goes in a card under the message (Settings: Draw tables as). The other choice, Aligned text in place, shows the table where it stood as aligned columns in a code block.
- The alignment colons (left, centre, right) are kept in Aligned text; the table widget draws every column the same way, so they are ignored there. needs-host-API: a table widget cell alignment (ui table column align).
- Aligned text is a code block: bold, italic and code in cells show as plain words, long cells are cut at Longest cell, and its width is the code block's own (no sideways scroll fade; the original scrolls a wide table with edge fades). needs-host-API: a markdown table rule in Yapfast's own message renderer (pulldown-cmark ENABLE_TABLES is off in crates/yapfast-iced/src/markdown.rs:1284), which would draw it in place with cell markdown.
- A table's text can only be found when each of its lines is under 500 characters (a replace's from) and a message holds 32 pieces of 500 characters in all; a bigger table keeps its text and, as a widget, is still drawn under it. The widget card holds 64 rows and cells, so a big table is cut at the rows you allow and says how many were left out.
- Raw / Table: one toggle per message (shown when Hide toggle is off) instead of one per table. Raw shows the table's text in a markdown code block, as the original's Raw does.
- Added: Draw tables as, Take the table's own text away, own messages on or off, Most tables in one message, Most rows drawn, Show bold/italic/code in cells, Longest cell in aligned text. The original has only Hide toggle.
- Not matched: cell hover rows and the original's 440 px cell width cap; the table widget sets its own look from the theme.
