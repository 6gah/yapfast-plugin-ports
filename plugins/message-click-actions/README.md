# Message Click Actions

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Click and double-click a message, with the keys you choose held, to reply, edit, react, pin, delete, quote or copy its text, raw text, link or IDs. Double-click edits your message and replies to others' by default; every other click needs keys held. Yapfast's own message keys (R, E, Delete, C, F, P, Up to edit your last) already cover the keyboard half of MessageUtilities, so this adds only the clicks. A port of Vencord's and Equicord's MessageClickActions and BetterDiscord's MessageUtilities.

**Port of** [MessageClickActions](https://github.com/Vendicated/Vencord/tree/ff5810de5ac334c912321d7528d6d923d28c2db5/src/plugins/messageClickActions) (Vencord, by Ven, GPL-3.0-or-later); [MessageClickActions](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/plugins/messageClickActions) (Equicord, by Ven, keircn, ZcraftElite, omaw, GPL-3.0-or-later); [MessageUtilities](https://github.com/mwittrien/BetterDiscordAddons/blob/3793cd86b60db12f4e2916f4f21dc7d9a88a1483/Plugins/MessageUtilities/MessageUtilities.plugin.js) (BetterDiscord, by DevilBro, see the original). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| On double-click (your messages) | None / Reply / Edit (your own messages) / Edit yours, reply to others' / React with your emoji / Pin or unpin / Delete (no question asked) / Copy text / Copy raw text / Copy link / Copy message ID / Copy author's user ID / Quote into the message box (default: Edit (your own messages)). Vencord and Equicord: double-click edits your own message. Reveal All Spoilers' 'double' switch uses the same double-click. Copy raw text keeps <@id> mentions. |
| On double-click (others' messages) | None / Reply / Edit (your own messages) / Edit yours, reply to others' / React with your emoji / Pin or unpin / Delete (no question asked) / Copy text / Copy raw text / Copy link / Copy message ID / Copy author's user ID / Quote into the message box (default: Reply). Vencord and Equicord: double-click replies to theirs. Delete removes the message at once, with no question and no undo, so pick its key with care. Copy raw text keeps <@id> mentions. |
| Keys held for a double-click | No key held / Shift / Ctrl / Alt / Super / Cmd / Ctrl + Shift / Alt + Shift / Ctrl + Alt (default: No key held). Exactly these keys, no others. Reveal All Spoilers uses Ctrl-click, and a double-click selects a word as it does anywhere, so a key here keeps that apart. |
| On a click with keys held (your messages) | None / Reply / Edit (your own messages) / Edit yours, reply to others' / React with your emoji / Pin or unpin / Delete (no question asked) / Copy text / Copy raw text / Copy link / Copy message ID / Copy author's user ID / Quote into the message box (default: None). Off by default. The originals delete on Backspace-click; Yapfast can't see a held Backspace or Delete, so a modifier key stands in for it. Delete removes the message at once, with no question and no undo, so pick its key with care. Raw text keeps <@id>. |
| Keys held for that click (your messages) | No key held / Shift / Ctrl / Alt / Super / Cmd / Ctrl + Shift / Alt + Shift / Ctrl + Alt (default: Alt). With 'No key held' every plain click on a message does the action: only pick that knowing it. |
| On a click with keys held (others' messages) | None / Reply / Edit (your own messages) / Edit yours, reply to others' / React with your emoji / Pin or unpin / Delete (no question asked) / Copy text / Copy raw text / Copy link / Copy message ID / Copy author's user ID / Quote into the message box (default: None). Delete removes the message at once, with no question and no undo, so pick its key with care. Copy raw text keeps <@id> mentions. |
| Keys held for that click (others' messages) | No key held / Shift / Ctrl / Alt / Super / Cmd / Ctrl + Shift / Alt + Shift / Ctrl + Alt (default: Alt). With 'No key held' every plain click on a message does the action. |
| Wait to tell a click from a double-click (ms) | integer, default 300. Only used when a click action and a double-click action use the same keys: the click waits this long for a second one. |
| More click actions | A list: Click, Keys held, On messages, Action, On. Each row maps one click and keys to an action on messages of yours, of others, or both. The first row that fits wins, before the settings above. Copy raw text keeps <@id> mentions. |
| Emoji for React | string, default 💀. A character, or a custom emoji as name:id. Reacting again takes yours back, as Discord's own click does. |
| Also add more emoji | Switch, off by default |
| More emoji | string. Separated by spaces or commas. At most 4 land: Yapfast lets a plugin react five times in ten seconds, so the rest are left out. They are only added, never taken back. |
| Quote also replies | Switch, on by default. Quote writes the message into the message box with > before each line and starts a reply to it, without a ping. |
| Not in direct messages | Switch, off by default |
| Say what was done | Switch, on by default. A short toast after a copy, a pin or unpin and a delete. Reply, edit, react and quote show for themselves. |

## Keybinds

- Clear the message box (Settings → Keybinds)

## Permissions

- `clipboard.write`: copy text to your clipboard when you click something in it
- `keybinds`: offers actions you can bind to keys; it never sees your keys
- `messages.read`: reads your messages
- `messages.send`: can send messages as you
- `servers.read`: reads server details

## What differs from the original

- Already in Yapfast, so not ported: keys on a message (Alt+Up steps onto one, then R replies, E edits, Delete deletes, C copies, F forwards, P pins; Alt+Enter marks unread; Up in an empty message box edits your last), which is MessageUtilities' hotkey half (docs/chat-ui.md:160-170, iced/shortcuts.rs), and the hover bar's reply, edit, react and pin (message/hover_bar.rs). Yapfast has no click or double-click action on a message, so this adds only those. Reveal All Spoilers owns Ctrl-click, so no default here uses Ctrl alone.
- Backspace-click and Delete-click (Vencord's and Equicord's delete, MessageUtilities' delete) need the plugin to know a letter key is held; message_click carries only Ctrl, Shift, Alt and Super. Those four stand in, as one or two together (exact match), for every click rule. needs-host-API: message_click held keys (Backspace, Delete, any key)
- Triple-click (Equicord) and the middle or right button are not sent: message_click is clicks 1 or 2, left button. So no triple-click action, no 'delay double-click for triple-click' switch. needs-host-API: message_click clicks 3 and a button field
- The originals' timing settings for text selection (hold threshold, selection hold timeout) have no equivalent: Yapfast sends the click as the button comes up and cannot say how long it was held, so a double-click that selects a word also acts. The only wait kept is Equicord's click timeout, used when a click and a double-click share keys, since Yapfast sends a double-click as 1, 2, 1. Builds before the double-click fix never send the 2 for a double-click on a message's text (the text takes the press), only two clicks, so two plain clicks on one message within that wait count as a double-click when a double-click rule fits the keys. Not checked on a live window. needs-host-API: message_click hold time
- Equicord's 'use the selected text for a quote' is not ported: a plugin cannot read the text selected in the timeline. needs-host-API: timeline selection text
- Quote replies without a mention ping is not possible: Yapfast starts a reply with its own default ping setting (Equicord quotes with the ping off). needs-host-API: discord.start_reply ping option
- Mark unread, Open thread and Open in browser are not offered: no host call marks a message unread or opens a thread of a message, and opening the link needs the open.app capability, which a click action does not deserve. Copy link covers the last. needs-host-API: messages.mark_unread, messages.open_thread
- System DMs are not told apart from other DMs, so Equicord's 'disable in system DMs' is not ported; 'Not in direct messages' covers every DM. needs-host-API: rooms.get system flag
- Pin, copy text, copy raw text, copy user ID and quote read the message first (messages.get), one call per click; a double click's single releases are ignored for a moment afterwards. BetterDiscord's copy raw is the message's body_raw (mentions as <@id>), copy text is the body as the timeline shows it.
- React toggles your first emoji as a click on its chip does (Equicord adds it, or takes it back if it is yours) and adds the extra emoji 300 ms apart, at most 4 (Equicord allows 8): Yapfast lets a plugin send, edit, delete or react five times in ten seconds, and a refused reaction is dropped without a word, so the list is capped to what fits. needs-host-API: a reaction burst outside the five-in-ten-seconds send limit. The emoji settings are text fields (a character or name:id), not a picker, because a setting cannot open the emoji picker. needs-host-API: emoji picker field in settings
- MessageUtilities' hotkey hints in the message menu, its Escape clears the message box, and its Quote, Note and Translate bindings that need other BetterDiscord plugins are not copied; Escape is a keybind you bind in Settings > Keybinds ('Clear the message box'), and Yapfast's menu cannot take a hint on its own rows.
- Added: one setting per click kind with a keys list, 'More click actions' (a table of click, keys, whose messages and action, first match wins), a toast switch, Delete warnings (a note on the settings page while any click deletes, and in the option text), and 'Not in direct messages'. Delete asks nothing, as in the originals.
- Defaults: double-click edits yours and replies to others' (Vencord's), reacting uses 💀 (Equicord's). The held-key click actions are off, because the originals' default (Backspace delete) cannot be made; Alt is the key preset for them.
- Equicord's click settings read as plain text to a settings reader because its page builds them in code; here they are selects with the same values (Equicord's own defaults: double-click edits yours and replies to others', single clicks off).
