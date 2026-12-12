# Decode Base64

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

A hover bar button and a menu row that find the Base64 in a message and show what it says, or copy it. Only text that decodes to readable text is shown. A port of Equicord's DecodeBase64 (BaseDecoder).

**Port of** [DecodeBase64](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/baseDecoder) (Equicord, by ThePirateStoner, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Click method | Decode / Copy decoded text (default: Decode). Change the button to decode base64 content of any message. |
| Shortest piece of Base64 to try | integer, default 8. Shorter words are mostly ordinary words that happen to look like Base64. |
| Show the hover bar button | Switch, on by default |

## Permissions

- `messages.read`: reads your messages
- `servers.read`: reads server details
- `clipboard.write`: copy text to your clipboard when you click something in it

## What differs from the original

- Yapfast's hover bar takes one click, so the original's Click method (left click decodes, right click copies, or the other way round) chooses what that one click does: show the decoded content or copy it.
- Words shorter than a setting (8 characters) are ignored, and only what decodes to readable text counts, because most short words are valid Base64.
- The hover bar button is Yapfast's eye icon with the tooltip Decode Base64; the original's arrow-return icon isn't one of the icons a plugin can use.
