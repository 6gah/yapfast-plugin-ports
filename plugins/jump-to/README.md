# Jump To

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Jump to the first message of a conversation from a button in its header, and to the first or last message of a channel, thread, DM or group chat from its menu. A message's menu also jumps to the first or last message that person wrote in the conversation. A port of Vencord's JumpToTop and Equicord's JumpTo.

**Port of** [JumpToTop](https://github.com/Vendicated/Vencord/tree/ff5810de5ac334c912321d7528d6d923d28c2db5/src/plugins/jumpToTop) (Vencord, by Kaerion, GPL-3.0-or-later); [JumpTo](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/equicordplugins/jumpTo) (Equicord, by Samwich, thororen, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Where it shows | heading |
| In channel, thread and group chat menus | Switch, on by default. Jump to first message and Jump to last message under a right click. |
| In a DM person's menu | Switch, on by default. The same two rows in the menu of the person you are chatting with, for the DM that is open. |
| In a message's menu | Switch, on by default. Jump to the first or last message that person wrote in the conversation. Uses Discord's search, so it can be slow in a big conversation and finds nothing in one Discord hasn't indexed yet. |

## Keybinds

- Jump to the first message (Settings → Keybinds)
- Jump to the last message (Settings → Keybinds)

## Permissions

- `messages.read`: reads your messages
- `messages.search`: searches your messages through Discord's search, as the search box does
- `servers.read`: reads server details
- `keybinds`: offers actions you can bind to keys; it never sees your keys

## What differs from the original

- One port covers Vencord's JumpToTop (a button in the conversation's header) and Equicord's JumpTo (menu rows). Yapfast has no up-arrow icon, so the header button and the First rows use the skip-back glyph and the Last rows skip-forward. The button is in every conversation; a forum post is not told apart from any other thread.
- The first message is asked of Discord (messages.history after "0", one message) and shown with messages.jump_to; Discord's client jumps to the message whose id is the channel's, which Yapfast cannot do. The last message is the newest page's last message. Either can take a moment; a toast says when Discord had nothing or didn't answer.
- Equicord's per-person jump uses a guild search only, so it works in servers; here it is Discord's search through messages.search (from:<id> in the open conversation), so it also works in a DM or group chat, and finds the first message by asking for the oldest hit of all of them (a second search at the last offset). A very old conversation or one Discord hasn't indexed finds nothing.
- A DM's person menu has the First and Last rows for the DM that is open (a person's menu doesn't name their DM). Added: three switches for where the rows show, and two keybinds (jump to the first and last message of the open conversation) you can bind in Settings > Keybinds.
