# Preview Message

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

A Preview button beside the composer that shows your draft rendered as it will look, with its length and how many messages it would take, in a dialog or a banner. A port of Vencord's PreviewMessage.

**Port of** [PreviewMessage](https://github.com/Vendicated/Vencord/tree/main/src/plugins/previewMessage) (Vencord, by Aria, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Show the preview | In a dialog / In a banner over the chat (default: In a dialog) |
| Show the length and message count | Switch, on by default |
| Characters per message | integer, default 2000. 2000 for most accounts, 4000 with Nitro. |
| Also show the text as typed | Switch, off by default |
| Open even when the draft is empty | Switch, off by default |

## Commands

- `/preview`: Preview the message you're writing

## Keybinds

- Preview the draft (Settings → Keybinds)

## Permissions

- `keybinds`: offers actions you can bind to keys; it never sees your keys
- `servers.read`: reads server details

## What differs from the original

- Vencord shows the preview as a message from Clyde in the channel; this shows it in a dialog or a banner, with the length, word count and how many messages it would take.
- Added: /preview, a keybind, and the text as typed under the rendered one.
- The eye button stays beside the composer when the draft is empty (a plugin's composer button can't follow the draft), and says so with a toast.
