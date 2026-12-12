# Copy File Contents

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

A Copy File Contents row on the menu of a message with a file, which copies a text file's contents to your clipboard without downloading it: source code, logs, JSON, subtitles and the rest. A message with several text files asks which. It can show the file first, turn Windows line endings into plain ones, and copy other files too, as text or as base64. A port of Vencord's CopyFileContents.

**Port of** [CopyFileContents](https://github.com/Vendicated/Vencord/tree/main/src/plugins/copyFileContents) (Vencord, by Obsidian, Nuckyz, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Show the file before copying | Switch, off by default. A window with the start of the file and a Copy button, as Discord's preview has. |
| Turn Windows line endings into plain ones | Switch, off by default |
| More extensions that are text | string. Comma separated. Common text and code files are known already. |
| Offer every file, not only text ones | Switch, off by default |
| A file that isn't text | Don't copy it, and say so / Copy what reads as text / Copy it as base64 (default: Don't copy it, and say so) |
| Say when it is copied | Switch, on by default |

## Permissions

- `clipboard.write`: copy text to your clipboard when you click something in it
- `messages.read`: reads your messages
- `media.read`: reads attachments and pictures
- `servers.read`: reads server details

## What differs from the original

- Vencord's button sits on a text file's preview; Yapfast gives plugins no button on a file card, so the row is on the message's menu (for a message with a file) and asks which file when there are several.
- Vencord copies only what Discord's preview loaded and won't copy a cut-off file; this reads the whole file, up to what one answer to a plugin carries (about 765 KB), and says so for a bigger one. Text longer than one copy from a plugin carries (about 1 MB) offers its first part.
- Added: show the file before copying, plain line endings, extra extensions, other files as text or base64, and a toast with the length copied.
- With Show the file before copying on, the window copies Discord's preview: the contents, then the name and size with Vencord's copy icon at the end (its tooltip Copy File Contents); Vencord's checkmark for two seconds after a copy is the toast Copied to clipboard! here.
