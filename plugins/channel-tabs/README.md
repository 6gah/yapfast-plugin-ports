# Channel Tabs

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Group the channels you visit in tabs over the conversation, like a browser: open a channel or DM in a new tab from its menu or the plus button, switch with a click or Ctrl+1 to 9, close with the X, a middle click or Ctrl+W, drag tabs into order, and keep a bookmark bar under them. Tabs come back at start as you left them, or as a set you saved. A port of ChannelTabs (Equicord, BetterDiscord).

**Port of** [ChannelTabs](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/equicordplugins/channelTabs) (Equicord, by TheSun, TheKodeToad, keifufu, Nickyux, DiabeloDEV, justjxke, keircn, GPL-3.0-or-later); [ChannelTabs](https://github.com/samfundev/BetterDiscordStuff/blob/a38bba78ddb961e7f1a8d98a99350dd420175584/Plugins/ChannelTabs/ChannelTabs.plugin.js) (BetterDiscord, by samfundev, l0c4lh057, CarJem Generations, see the original). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| At start | heading |
| On startup | The open conversation / Last session's tabs / The saved start set (default: The open conversation). Which tabs open when Yapfast starts: one tab with the open conversation, the tabs of the last session, or the start set saved from a tab's menu (Save open tabs as the start set). |
| Look | heading |
| Where to show the tab bar | Top / Bottom (default: Top) |
| Show the tab bar | Switch, on by default. Off, the tabs are kept but not drawn; the keybinds still work. |
| Show the bookmark bar | Switch, on by default |
| Wider tabs and bookmarks | Switch, off by default. Extend the length of tabs and bookmarks for larger monitors. |
| Tab width | slider, default 100. In percent of the usual width. |
| Open new tabs in compact mode | Switch, off by default. A compact tab is its icon alone; Compact in a tab's menu switches one. |
| Expand a compact tab while it is selected | Switch, on by default. The selected tab shows its full channel name even when compact. |
| Show tab numbers | Switch, off by default. Numbered badges on the first nine tabs, for the Ctrl+1 to 9 keybinds. |
| Where the number goes | Left, before the icon / Right, after the name (default: Left, before the icon) |
| Badges | heading |
| Unread dot on tabs | Switch, on by default |
| Mention count on tabs | Switch, on by default |
| Unread dot on the selected tab | Switch, on by default |
| Mention count on the selected tab | Switch, on by default |
| Unread dot on bookmarks | Switch, on by default |
| Mention count on bookmarks | Switch, on by default |
| Behaviour | heading |
| Switch to an existing tab | Switch, off by default. Switch to the tab if one already shows the channel you open from the sidebar. |
| Open a new tab for each channel | Switch, off by default. Create a new tab if none shows the channel you open; off, the current tab follows you. |
| Rapid navigation | Switch, off by default. Quickly moving between channels replaces the current tab instead of opening new ones. |
| Rapid navigation window | slider, default 3. Seconds within which a new channel replaces the current tab. |
| One tab per server | Switch, off by default. Opening another channel of a server reuses that server's tab. |
| Most open tabs | slider, default 0. 0 is no limit; past the limit a new tab replaces the current one. |
| Switch to a tab opened from a menu | Switch, on by default. Open in new tab switches to the new tab at once. |
| Switch to a tab opened with the plus button or the new tab key | Switch, on by default |
| Bookmarks open apart from the tabs | Switch, on by default. A bookmark opens its channel without changing the tabs; off, it opens in the current tab. |
| Keys | heading. The keys themselves are in Settings, Keybinds. |
| Ctrl+1 to 9 switch tabs | Switch, on by default |
| How many tabs the number keys reach | slider, default 3 |
| Ctrl+W closes the tab | Switch, on by default |
| Ctrl+T opens a tab | Switch, on by default |
| Ctrl+Tab cycles tabs | Switch, on by default |

## Keybinds

- Close the current tab (Settings → Keybinds)
- Open a new tab (Settings → Keybinds)
- Next tab (Settings → Keybinds)
- Previous tab (Settings → Keybinds)
- Reopen the last closed tab (Settings → Keybinds)
- Switch to tab 1 (Settings → Keybinds)
- Switch to tab 2 (Settings → Keybinds)
- Switch to tab 3 (Settings → Keybinds)
- Switch to tab 4 (Settings → Keybinds)
- Switch to tab 5 (Settings → Keybinds)
- Switch to tab 6 (Settings → Keybinds)
- Switch to tab 7 (Settings → Keybinds)
- Switch to tab 8 (Settings → Keybinds)
- Switch to tab 9 (Settings → Keybinds)

## Permissions

- `servers.read`: reads server details
- `messages.read`: reads your messages
- `ui.modify`: can change Yapfast's interface
- `keybinds`: offers actions you can bind to keys; it never sees your keys
- `storage`: keeps its own data

## What differs from the original

- The tab strip is Yapfast's own (ui.set_tabs, host round 21): the window draws the tabs over the conversation's header (or under the composer), scrolls them sideways, lights the open one, closes on the X or a middle click, reorders by drag and numbers the first nine; this plugin keeps the tabs, their history, the closed ones and the bookmarks and does what the original does on each click, key and channel switch (createTab, closeTab, handleChannelSwitch, moveToTab, openStartupTabs, reopenClosedTab, navigateToBookmark).
- Keybinds are Yapfast's (Settings, Keybinds), suggested as the original's: Ctrl+W close, Ctrl+T new, Ctrl+Tab and Ctrl+Shift+Tab cycle, Ctrl+Shift+T reopen, Ctrl+1 to 9 switch. The original's own keybind recorder, its 'Enable ... shortcut' switches and the number-key count are kept as switches that gate the keybinds.
- The tab's right-click menu is the original's (Mark as read, Compact, Close tab, Close other tabs, Close tabs to the right, Close tabs to the left, Reopen closed tab) plus Bookmark and Save open tabs as the start set; the start set replaces the original's tab-set preview component (onStartup 'preset' opens the saved set).
- A bookmark folder opens a dialog listing its bookmarks (the original's popout); a bookmark is edited, named, deleted or put in a new folder from a dialog (the original's edit modal). Bookmark folder colours and icons are kept in storage but Yapfast draws a folder pill with the kit's folder icon.
- Not ported: the fifteen animation switches (Yapfast's motion is the theme's), the resize handle and tab height scale (the tab width is a slider), render all tabs (no per-tab scroll cache), compact tabs expanding on hover, the new tab button following the tabs (Yapfast's plus is always after the tabs), status indicators on DM tabs and the persisted unread fallback (the window reads unread and mentions live from the room), the user menu's Open in New Tab (a person's menu names no DM room), Discord's special pages as tabs (quests, shop, library, discovery, nitro, icymi; Yapfast has none of them), and BetterDiscord's quick settings, nav buttons, wrap tabs, privacy mode, radial status and typing badges.
- BetterDiscord's badge switches are kept where the host draws the badge: unread dot and mention count on tabs, on the selected tab and on bookmarks (favourites); its 'always focus new tabs' gates the plus button and Ctrl+T.
- Mark as read goes through discord.mark_read, as the room's menu does.

## Notes

- Tabs, the start set and bookmarks are kept in the plugin's storage, per profile; the original keeps them per account.
