# Sidebar Chat

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Open a channel, thread or DM beside the conversation you are in, from its menu (Open Sidebar Chat) or a person's menu, and step back to the one before with Open Previous Chat (a keybind). It stays beside other rooms and comes back on the next start. Yapfast's own Split View plugin does the opening with Ctrl+click as well; this is the Equicord SidebarChat's menu rows and its Open Previous Chat. Popout windows are not possible in Yapfast. A port of Equicord's SidebarChat.

**Port of** [SidebarChat](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/equicordplugins/sidebarChat) (Equicord, by Joona, justjxke, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Keep the sidebar chat open across restarts | Switch, on by default. Reopens the room beside the conversation once, soon after Yapfast starts. |
| Open Sidebar Chat in a person's menu | Switch, on by default. Opens your direct message with them beside the open conversation. It finds the direct message by the person's name, so two people who share one name may open the wrong one. |
| Say when a conversation can't open beside | Switch, on by default. Voice channels, forums, locked channels, message requests and the open conversation itself cannot. |
| Sidebar chats remembered | slider, default 10. How many rooms Open Previous Chat can step back through. |

## Keybinds

- Open previous sidebar chat (Settings → Keybinds)
- Close the sidebar chat (Settings → Keybinds)

## Permissions

- `storage`: keeps its own data
- `servers.read`: reads server details
- `people.read`: reads people's profiles
- `keybinds`: offers actions you can bind to keys; it never sees your keys
- `startup.open`: opens a conversation or page of its choice when Yapfast starts

## What differs from the original

- Partly built in or already ported: Yapfast's own room-beside panel (the thread panel's place) is the sidebar, with its own history, composer, header and width, and the Split View port (split-view) already opens rooms there from a menu, Ctrl+click and a notification and keeps the room across restarts. This port adds the original's wording and rows (Open Sidebar Chat on channel, thread, group DM and person menus) and Open Previous Chat; running both is fine.
- Popouts are not possible: the original's Popout chat row, its popout header button, Keep popout chats across restarts and Keep popout windows on top open a second Discord window; Yapfast has one window and no call opens another. They are left out.
- The pane's header (name, close) and the room's own pane behaviour are Yapfast's: the original's width store and the resize handle are not copied.
- Open Previous Chat is a keybind (Settings > Keybinds; none bound by default) instead of a Vencord toolbox action, and Close the sidebar chat is one too; a plugin cannot add a button to the pane's header. It steps through the last rooms that were beside (the number is a setting, 2 to 30), skipping the one beside now and the open conversation, which kept across restarts as the original keeps its sidebar state only for the last room.
- A person's menu row opens your direct message with them, found by their name among your DM rows (Yapfast gives a plugin no call from a person to their DM): two people who share a name may open the wrong one, and a person you have no DM with says so. The original opens the DM, creating it when there is none.
- Yapfast refuses what cannot sit beside a conversation (the open room itself, a voice channel, a forum, a locked channel, a message request, Matrix rooms); a toast says so, with a switch to leave it off.
- Added: the Keep the sidebar chat open across restarts switch is the original's persistSidebar (reopened once in the first minute after start, which needs the startup.open capability); the remembered-rooms count, the refusal toast and the person's menu switch are new.

## Notes

- Needs a click or a keybind for each opening (Yapfast's rule for ui.open_beside); the restart reopening is the one exception.
