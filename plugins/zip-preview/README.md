# Zip Preview

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

A menu row on messages with a ZIP, JAR, APK, EPUB or Office file that lists what is inside it, folder by folder with sizes, without downloading it; click a file to read it as text and copy it. It reads the table of contents, and unpacks only the one file you open (up to 64 KB). A port of Equicord's ZipPreview.

**Port of** [ZipPreview](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/zipPreview) (Equicord, by justjxke, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Most entries listed | integer, default 40. Not in Equicord, which shows the first 1000: a dialog here holds about 60 rows. |

## Permissions

- `messages.read`: reads your messages
- `media.read`: reads attachments and pictures
- `servers.read`: reads server details
- `clipboard.write`: copy text to your clipboard when you click something in it

## What differs from the original

- Yapfast reads the attachment through its own session (from what it already holds, or from Discord's CDN), and one answer carries about 750 KB, so a bigger archive says so instead of being listed.
- ZIP64 archives aren't listed.
- Equicord's preview opens inline in the file attachment under a small chevron; a plugin can't draw inside an attachment, so it opens from the message's menu (Look inside the ZIP) in a dialog with the same folder browser.
- Equicord's file view colours the code and has a download button; here a file opens in the dialog as plain text in a code block (64 KB at most) with Copy and Back.
