# Collapse Embeds

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

A button under a message that folds its link previews and bots' embeds, and its pictures and files, into one muted line, and opens them again. Remembers what you folded. A port of BetterDiscord's CollapseEmbeds.

**Port of** [CollapseEmbeds](https://github.com/Zerthox/BetterDiscord-Plugins/tree/070dd1cdaeb505a219f01c3da409e7e8aae717ef/src/CollapseEmbeds) (BetterDiscord, by Zerthox, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Collapse by default | Switch, off by default. Collapse all embeds and attachments at first. A message you opened or folded yourself keeps what you chose while Save collapsed states is on. |
| Embeds | Switch, on by default. Add the button to messages with link previews or bots' embeds. |
| Attachments | Switch, on by default. Add the button to messages with pictures, videos, files or stickers. |
| Name what is folded | Switch, on by default. Say what a folded line holds: a site or title for an embed, file names for attachments. |
| Save collapsed states | Switch, on by default. Keep each message's folded or open state between restarts. |
| Save duration in days | integer, default 30. How long to keep a message's state after you last saw it. |

## Permissions

- `messages.filter`: can hide messages from you
- `messages.read`: reads your messages
- `storage`: keeps its own data

## What differs from the original

- Checked against Yapfast: Settings > Messages has Show link previews (hides every link preview for you, crates/yapfast-iced/src/settings/pages/messages.rs:59) and Collapse long messages (long text only, collapse_long), and the ports Unsuppress Embeds, Message Link Embeds, Rich Magnet Links and File Pills do not fold anything. None folds one message's embeds or attachments with a remembered state, so that part is ported.
- One button per message and kind, not one per embed or per file: a decoration hides all of a message's link previews and bots' embeds (hide_embeds), or all its pictures, videos, files and stickers (hide_media), together. The remembered state is therefore per message, not per embed or attachment address.
- The button is Yapfast's eye icon (crossed eye while open, to fold; eye while folded, to open) in a small row under the message, not the original's chevron beside the embed that shows only on hover. A plugin's row cannot sit inside the embed or show only on hover, and it is drawn on every message that has embeds or files. needs-host-API: a hover-only or inline (inside the card) fold control for a message's embeds.
- A folded line says what is folded, as the original's placeholder does: an embed's site, else its author, else its title, else the address host; file names for attachments (and a sticker count). Added: Name what is folded can turn this into plain counts.
- Sticker-only and picture messages fold through hide_media, which also covers stickers; the original folds attachments only.
- Added: Embeds and Attachments switches to choose which kinds get the button. The original's settings are all kept: Collapse by default, Save collapsed states and Save duration in days (a state not seen for that long is forgotten at start and when the duration is edited; each time a message is shown its seen time is refreshed and saved at most once a minute, as the original does).
- The plugin only knows a message's embeds and files from what it saw arrive, from the history it reads (up to 100 messages when a conversation opens) and from a messages.get for one it hasn't seen (once); a message it has not been told about shows no button until that answer arrives. needs-host-API: embeds/attachments counts in the decorate request.
- Uses the host's messages.filter hide_embeds and hide_media for this person only; nothing is changed for others. Suppressing embeds for everyone (Discord's X) is the Unsuppress Embeds port.
