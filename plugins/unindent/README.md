# Unindent

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Trims the shared leading indentation inside the code blocks you send, so pasted code is not pushed to the right. A port of Vencord's Unindent.

**Port of** [Unindent](https://github.com/Vendicated/Vencord/tree/main/src/plugins/unindent) (Vencord, by Ven, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Fix edits too | Switch, on by default |
| Turn tabs into four spaces first | Switch, on by default |
| Drop blank lines at the start and end of the block | Switch, off by default |

## Permissions

- `messages.intercept`: can change what you send

## What differs from the original

- Vencord also trims code blocks in messages other people sent, as they are drawn. Yapfast has no hook that rewrites how a received block is laid out, so this port trims the blocks you send and edit.
- Added: tabs, edits and blank edge lines as switches.
