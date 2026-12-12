# Copy User Mention

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

A row in a person's menu that copies their mention, <@id>, to your clipboard. Yapfast's own Mention row already puts the mention in your composer. A port of Equicord's CopyUserMention. Similar: Copier, which also copies mentions.

**Port of** [CopyUserMention](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/copyUserMention) (Equicord, by Cortex, castdrian, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Say when it is copied | Switch, off by default |

## Permissions

- `clipboard.write`: copy text to your clipboard when you click something in it

## What differs from the original

- Yapfast already has 'Mention' in a person's menu (puts @them in your composer), so this port doesn't do that; it adds only what Yapfast lacks: copying the mention, <@id>, to your clipboard. Yapfast's own Copy ID copies the bare id (Developer Mode), not a mention.
- Added: a toast saying it was copied (off by default; the original copies silently).
- Yapfast shows the row in a person's menu; there is no separate menu for a mention in a message to add it to.
