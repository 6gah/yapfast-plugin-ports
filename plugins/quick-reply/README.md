# Quick Reply

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Step through the open conversation's messages with keys to reply to them or edit your own, one keypress at a time, without the mouse. Bind the four keys in Settings > Keybinds. A port of Vencord's and Equicord's QuickReply.

**Port of** [QuickReply](https://github.com/Vendicated/Vencord/tree/main/src/plugins/quickReply) (Vencord, by fawn, Ven, pylix, GPL-3.0-or-later); [QuickReply](https://github.com/Equicord/Equicord/tree/main/src/plugins/quickReply) (Equicord, by fawn, Ven, pylix, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Skip messages from blocked people | Switch, on by default. Stepping passes over people you blocked on Discord. |
| Skip messages from bots | Switch, off by default |
| Reply to your own messages too | Switch, on by default |
| At the newest or oldest message | Stay on it / Wrap round to the other end (default: Stay on it). Vencord clears the reply here; Yapfast has no call for that, so the choice is to stay put or to wrap round to the other end. |
| Scroll to the message | Switch, on by default. Vencord scrolls only when the message is off screen; Yapfast can't tell what is on screen, so this scrolls to it every time. Vencord always scrolls, so it is on to start with. |

## Keybinds

- Reply to the previous message (Settings → Keybinds)
- Reply to the next message (Settings → Keybinds)
- Edit the previous message of yours (Settings → Keybinds)
- Edit the next message of yours (Settings → Keybinds)

## Permissions

- `keybinds`: offers actions you can bind to keys; it never sees your keys
- `messages.read`: reads your messages
- `people.read`: reads people's profiles
- `servers.read`: reads server details

## What differs from the original

- Yapfast already edits your last message with Up in an empty composer and replies or edits with R / E after Alt+Up steps onto a message (crates/yapfast-iced/src/timeline/keys.rs, composer.rs UpFromEmpty). This port adds only what is missing: stepping a reply or an edit back and forth through the messages with one key each.
- Reply up and reply down start on Ctrl+Up and Ctrl+Down, as in Vencord (bound once, the first time the plugin is on; change them in Settings > Keybinds). The four actions are reply up, reply down, edit up and edit down; the edit ones have no key until you bind one.
- A keybind works wherever Yapfast hears it, not only while the composer has focus (needs-host-API: keybinds[].scope).
- Vencord's Ping reply by default (follow NoReplyMention / enabled / disabled) is not offered: discord.start_reply takes no mention choice (needs-host-API: discord.start_reply.mention).
- Going past the newest or oldest message clears the reply in Vencord; Yapfast can't clear a reply or end an edit (needs-host-API: discord.cancel_reply, discord.cancel_edit), so the choice is stay or wrap round.
- The plugin can't see a reply or edit you started with the mouse (needs-host-API: a reply_started / edit_started event), so stepping continues from its own last step in the room, and starts at the newest after you send or change room.
- Vencord scrolls to the message only when it is off screen; Yapfast has no way to tell, so Scroll to the message scrolls every time (needs-host-API: timeline.visible). It is on by default, as Vencord always scrolls.
- Messages of types a reply can't target (system messages) and channels you can't send in aren't filtered out: Yapfast's messages carry no type and there is no channel permission read; the host refuses the reply quietly.
- Added: skip bots, whether to reply to your own messages, wrap round at the ends. Skipping blocked people uses people.blocked; Discord's ignored list isn't readable (needs-host-API: people.ignored).
