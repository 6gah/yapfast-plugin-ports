# Split View

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Opens a channel, thread or DM beside the open one, with its own messages, composer and width: from its menu, with Ctrl+click or a middle click on its row, by dragging its row onto the conversation's right half, or from a message notification's Open in split view. Ctrl+clicking the open room moves it to the split and the conversation goes back to the room before it. The split's head swaps sides, Ctrl+Tab moves typing between the two sides and Ctrl+W closes it while it shows, a dot marks it when someone writes there while you type elsewhere, and it stays beside other rooms, the friends list and a call, and comes back on the next start. A port of Yapfast's own Split view (not a Vencord plugin). Similar: Sidebar Chat.

**Port of** [Split view (Yapfast)](https://github.com/yapfast/yapfast/pull/344) (Yapfast, by 6gah, GPL-3.0-or-later); [Drag rows into split view (Yapfast)](https://github.com/yapfast/yapfast/pull/348) (Yapfast, by 6gah, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Split view | Switch, on by default. A channel, thread or DM opens beside the open one with its own messages and composer. Off, the plugin does nothing and a split goes away. Not offered for voice channels, forums, locked channels, message requests or Matrix rooms. |
| Ctrl+click and middle click to open | Switch, on by default. Ctrl+click or a middle click on a channel or DM in the sidebar opens it in the split. Off, those clicks open the room as a plain click does. |
| Drag rows to open | Switch, on by default. Drag a channel or DM row onto the conversation's right half and let go to open it in the split. Off, letting go there does nothing. |
| Notification button | Switch, on by default. A message's notification offers Open in split view beside Open. Linux only; Windows' notifications keep Open alone. |
| Unread dot | Switch, on by default. If someone else writes in the split while you're typing on the other side, a dot shows by its name until typing moves to it. |
| Reopen the split on start | Switch, on by default. If Yapfast closes with a split open, it comes back on the next start. Turning this off also forgets the kept room. |

## Keybinds

- Move typing to the other side of the split (Settings → Keybinds)
- Close the split view (Settings → Keybinds)

## Permissions

- `storage`: keeps its own data
- `servers.read`: reads server details
- `messages.read`: reads your messages
- `channels.decorate`: marks, explains or hides rows in your channel list, the people in voice channels and the room in split view, and hears rows you drag beside the conversation
- `keybinds`: offers actions you can bind to keys; it never sees your keys
- `startup.open`: opens a conversation or page of its choice when Yapfast starts
- `notifications.intercept`: sees your notifications about messages and can change them, add buttons to them, keep them back or show them through Do Not Disturb

## What differs from the original

- A plugin, not part of Yapfast: the pane is Yapfast's own room-beside panel (ui.open_beside), so it has history, replies, files, mentions and emoji, its own width (half the room beside the sidebar until dragged; a double click on its edge goes back to half), and it stays beside other channels, servers, DMs, the friends list and a call. Voice channels, forums, locked channels, message requests and Matrix rooms are refused by Yapfast (the menu row still shows for a voice channel and says so in a toast).
- The Split view switch is on by default here (the pull request's is off): installing and enabling the plugin is the opt-in. Turn it off and a split goes away, the menu rows hide, a dragged row does nothing and Ctrl+click opens a room as a plain click.
- Ctrl+click and middle click take the click in place of the room opening (row_clicks is fixed in the manifest); with 'Ctrl+click and middle click to open' off, the plugin opens the room plainly for them, so those clicks act as a plain click rather than as Yapfast's own Ctrl+click.
- Dragging a row (row_drags is fixed in the manifest): with 'Drag rows to open' or Split view off, Yapfast still draws the drag and the drop zone while the plugin is enabled, and letting go there does nothing; in the pull request the window then doesn't follow the pointer at all.
- Ctrl+Tab and Ctrl+W are keybinds of Settings > Keybinds that work only inside Yapfast's window and only while a split shows (scope window, when split): suggested at first, and changeable or removable there, rather than fixed keys.
- The unread dot needs messages.read: the plugin is told each new message so it can see one land in the split while typing is on the other side.
- Settings are on the plugin's page, not in Settings > Messages, and the room kept for the next start is in the plugin's own storage (split_room), not layout.json. Reopen on start uses startup.open: the kept room opens once, in the first minute after start, once a conversation is open.
- The notification button is Linux only, as the original: Windows' toasts keep Open alone.

## Notes

- The Split view of Yapfast's own pull requests #344 and #348 is owner work, so this port follows those pull requests' wording: 'Open in split view', Swap sides, Drag rows to open, and the settings Split view, Ctrl+click and middle click to open, Notification button, Unread dot, Reopen the split on start.
