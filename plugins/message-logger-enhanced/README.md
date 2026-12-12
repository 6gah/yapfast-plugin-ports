# Message Logger Enhanced

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Keeps deleted messages on screen and remembers edits, with ghost-ping detection, a whitelist and blacklist of servers, channels and people, saved pictures, edit diffs and a log window with search filters (user:, channel:, has:, before:). Export and import read Equicord's own log file. A port of Equicord's MessageLoggerEnhanced with the MessageLogger it builds on. Message Logger does much of the same: running both logs every message twice, so use one.

**Port of** [MessageLoggerEnhanced](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/messageLoggerEnhanced) (Equicord, by Aria, keircn, GPL-3.0-or-later); [MessageLogger](https://github.com/Equicord/Equicord/tree/main/src/plugins/messageLogger) (Equicord, by rushii, Ven, AutumnVN, Nickyux, Kyuuhachi, sadan, justjxke, f3tch, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Delete Style | Red text / Red overlay (default: Red text). The style of deleted messages |
| Strikethrough Deleted | Switch, off by default. Draw the words of deleted messages struck through |
| Fade Deleted | Switch, off by default. Draw deleted messages faded |
| Deleted Tag | Switch, off by default. Mark deleted messages with a deleted tag beside the time |
| Log Deletes | Switch, on by default. Whether to log deleted messages |
| Collapse Deleted | Switch, off by default. Whether to collapse deleted messages, similar to blocked messages. A strip over the conversation opens them. |
| Log Edits | Switch, on by default. Whether to log edited messages |
| Inline Edits | Inline / A line under it / A card / Only in the menu (default: Inline). Whether to display edit history as part of message content, and how |
| Edits Shown | integer, default 5. How many earlier versions of an edited message show |
| Show Edit Diffs | Switch, off by default. Show visual differences between edited message versions |
| Separated Diffs | Switch, off by default. Separate addition and removals in diffs for a more readable differential |
| Save Messages | Switch, on by default. Whether to save the deleted and edited messages. |
| Ignore Bots | Switch, off by default. Whether to ignore messages by bots |
| Ignore Webhooks | Switch, off by default. Whether to ignore messages by webhooks |
| Ignore Self | Switch, off by default. Whether to ignore messages by yourself |
| Ignore Self Edits | Switch, off by default. Whether to ignore edits by yourself |
| Ignore Muted Guilds | Switch, off by default. Messages in muted guilds will not be logged. Whitelisted users/channels in muted guilds will still be logged. |
| Ignore Muted Channels | Switch, off by default. Messages in muted channels will not be logged. Whitelisted users/channels in muted guilds will still be logged. |
| Always Log Direct Messages | Switch, on by default. Always log DMs |
| Always Log Current Channel | Switch, on by default. Always log current selected channel. Blacklisted channels/users will still be ignored. |
| Cache Messages From Servers | Switch, off by default. Usually only DMs, whitelisted ids and the conversations you opened are remembered. On, messages from every server are too, up to the cache limit, so more edits and deletes are caught. |
| Cache Limit | integer, default 1000. Maximum number of messages to remember. The oldest are forgotten past it. 0 means as many as fit (5000). |
| Message Limit | integer, default 200. Maximum number of messages to save. Older messages are deleted when the limit is reached. 0 means no limit (up to 5000). |
| Time Based Cleanup Minutes | integer, default 0. Automatically remove messages from servers that are older than this many minutes. Set to 0 to disable time-based cleanup. |
| Preserve Current Channel | Switch, on by default. When enabled, messages in your currently selected channel are not affected by time-based cleanup. |
| Clear Logs On Restart | Switch, off by default. Clear logs when Yapfast signs in to Discord. |
| Save Images | Switch, off by default. Save deleted attachments. |
| Attachment Size Limit In Kilobytes | integer, default 512. Maximum size of an attachment in kilobytes to save. Larger attachments are not saved. |
| Attachment File Extensions | string, default png,jpg,jpeg,gif,webp,mp4,webm,mp3,ogg,wav. Comma separated list of file extensions to save. Attachments with file extensions not in this list will not be saved. |
| Permanently Remove Log By Default | Switch, off by default. A message menu's remove-history row deletes the log permanently. |
| Hide Message From Message Loggers | Switch, off by default. Adds a message menu row to delete your own message without other loggers keeping it: it is edited to the replacement text first, then deleted. Might not be safe, use at your own risk. |
| Hidden Message Replacement | string, default redacted eh. The message content to replace the message with when using the hide message from message loggers feature. |
| Sort Newest | Switch, on by default. Sort logs by newest. |
| Show Where Message Is From | Switch, off by default. Show message channel/author name and server name |
| Messages To Display At Once In Logs | integer, default 100. Number of messages to display at once in logs & number of messages to load when loading more messages in logs. |
| Export Format | JSON / Plain text (default: JSON). What Export logs writes. Import logs reads the JSON file, Equicord's own format. |
| Notify On Ghost Pings | Switch, off by default. Show a notification when a message that mentioned you is deleted. |

## Commands

- `/messagelog search?`: Open the log of deleted, edited and ghost-pinged messages

## Permissions

- `messages.read`: reads your messages
- `messages.retain`: keeps messages after they're deleted
- `messages.filter`: can hide messages from you
- `messages.send`: can send messages as you
- `storage`: keeps its own data
- `files.save`: saves files where you choose
- `files.open`: reads files you pick for it
- `media.read`: reads attachments and pictures
- `servers.read`: reads server details
- `people.read`: reads people's profiles
- `notifications`: shows notifications
- `clipboard.write`: copy text to your clipboard when you click something in it

## What differs from the original

- Built-in check (Yapfast round 13): Yapfast keeps a deleted row on screen and draws it, but only for a plugin that holds messages.retain (crates/yapfast-core/src/plugins/retention.rs:1-12, state in application.rs:709-712, drawn at yapfast-iced/src/message/mod.rs:207-247); it keeps no edit history, no ghost-ping record, no log window and no whitelist, so nothing is dropped from this port. Its own Hide this deleted message row (menus.rs:1122) is used as it is.
- Stands alone: Enhanced needs Vencord's/Equicord's MessageLogger, so the base plugin's settings (Delete Style, Log Deletes, Collapse Deleted, Log Edits, Inline Edits, Show Edit Diffs, Separated Diffs, Ignore Self Edits) are on this page too, in their own section. Message Logger (the other port) does much of the same: running both logs every message twice, so use one of them (warned on the page, in the description and here).
- Settings follow Enhanced's list in its words and order: Save Messages, Save Images, Sort Newest, Cache Messages From Servers, Ignore Bots, Ignore Webhooks, Ignore Self, Ignore Muted Guilds and Channels, Always Log Direct Messages, Always Log Current Channel, Permanently Remove Log By Default, Hide Message From Message Loggers and its replacement text, Show Where Message Is From, Messages To Display At Once In Logs, Message Limit, Attachment File Extensions, Cache Limit, Time Based Cleanup Minutes, Preserve Current Channel, Clear Logs On Restart, and the Open Logs, Export Logs, Import Logs and Clear Logs buttons, in sections of Yapfast's own settings form.
- Whitelisted and Blacklisted IDs are two lists you pick from, not typed ids: servers, channels and DMs by name with the server's icon, and people by name with their avatar. The order is Enhanced's: a user outranks a channel, a channel a server, a whitelist keeps and a blacklist ignores at its own level, Always Log Direct Messages comes before the blacklist, a ghost ping is kept past everything but a blacklisted bot or webhook. Vencord's Ignore Users, Channels and Guilds are the blacklist.
- The menus are Enhanced's rows as flat rows (Yapfast has no sub menu): Open Logs For Channel, User and Server, Blacklist and Whitelist Channel, User and Server (the row puts it on the list, moves it from the other, or takes it off, and a toast says which), Remove Message (Temporary) and (Permanent), Delete Message (Hide From Message Loggers), Clear Message Log on a channel, and Message Edit History. Open Logs is the header button, a /messagelog command and the Open Logs button.
- The log window has Enhanced's Deleted, Edited and Ghost Pinged tabs (a segmented control: Yapfast's tabs would put all three tabs' messages in one 256-row window), Filter Messages with Enhanced's user:, from:, channel:, in:, server:, guild:, message:, has:, before:, after:, around: filters and ! to negate, Sort, Clear Visible Logs, Clear All Logs behind an Are you sure alert, Empty eh with Import Logs, and No results with the other tabs to try. A message is a row with its avatar, name and time, its words, and Show Where Message Is From in red for deleted ones.
- The per-message right-click menu of the window (Jump To Message, Open user profile, Copy Content, Copy User ID, Message ID, Channel ID, Server ID, Delete Log) opens under a message when you press it, as buttons and a Copy list: a plugin window has no right click. Messages are not grouped by author under one header, and Load More shows the next page instead of adding to the list (the window holds 256 rows and cells), with Previous to go back.
- Export Logs and Import Logs use Equicord's own file ({ messages: [ { message_id, channel_id, status, message } ] }), so a log moves between the two. A save holds 768 KiB, so a bigger log is saved in parts you pick one by one; an import reads up to 24 MB, a record at a time, adds what is not there yet (Enhanced's wipes the log first, its tooltip says it does not) and skips what it cannot read. A plain text export is added.
- Edits show as Inline Edits says: the earlier versions dimmed above the message with (edited) and the time on hover, a line, a card, or only in the menu. Show Edit Diffs draws the words that went struck in red and the new ones in green; Separated Diffs shows the earlier text with what went marked. The colours are Yapfast's danger and success tones, which follow the theme.
- Deleted messages are drawn by Yapfast (messages.retain_style): Delete Style Red text or Red overlay as in Vencord, with strikethrough, faded and a deleted tag added. Collapse Deleted hides the deleted rows of a conversation and a strip over it says how many and opens them, as blocked messages do.
- Deleted pictures are kept in the plugin's store (Save Images, at most 700 KB each and 6 MB all together, the oldest going first) and saved from the log with Save, not to a folder, so there is no image folder, logs folder or Open Image Cache Folder. Attachment Size Limit is in kilobytes, not megabytes.
- The log is stored in pieces of 250 KB, because a stored value is one answer of at most 1 MiB, and holds at most 5000 messages whatever Message Limit says (0 means that many); a burst of deletions is written once, 0.8 s later. Cache Limit and the message cache count at most 5000 too.
- Remembering messages: Yapfast hands over every message, so the plugin keeps what it needs itself. Enhanced's cache of DMs, whitelisted ids and (with Cache Messages From Servers) everything is kept, and so are the messages of the 12 conversations you opened last, seeded from what Yapfast has loaded when you open one, as Discord's message store is. An edit to a message in any other server channel is not seen; a deletion is, when Yapfast had it loaded.
- Ignore Muted Guilds and Ignore Muted Channels follow servers.list, asked at start and at most every 5 minutes when one is on. Ignore Muted Categories is not here: needs-host-API: rooms.get / rooms.list category (a channel does not say which category it is in).
- Rows of messages the rules leave out are still kept by Yapfast (messages.retain keeps every deleted row); the plugin hides them again with its own decoration. needs-host-API: per-message messages.retain opt-out.
- Not here: Show Logs Button (the header's Open Logs button is always there; needs-host-API: a header button that follows a setting), Blacklist and Whitelist for a server folder (needs-host-API: a folder menu target), the clickable (edited) marker and Equicord's Toggle Deleted Highlight and Clear history hover button (a hover-bar button cannot know a message has a history), and ghost pings from @everyone are only noticed when Yapfast says the message mentions you.
- Hide Message From Message Loggers edits the message to the replacement text and then deletes it (Enhanced deletes and sends a new message with the same nonce): another logger keeps the replacement. Both need a click (messages.send) and share the five sends in ten seconds. The edit and deletion that come back are not logged, and its kept row is hidden.
- Added: Notify On Ghost Pings (off), Edits Shown, a plain text export, Delete Log from the window, the Collapse Deleted strip, searching earlier versions of an edited message in Filter Messages, and the Clear Message Log of a channel from Equicord's MessageLogger.
- Clear Logs On Restart clears when Yapfast signs in to Discord (account_ready), the nearest Yapfast has to a restart.

## Notes

- Yapfast hands over a deleted message as it was when it had it loaded, so deletions in conversations you were watching are logged.
- It costs: one messages.history call each time you open a conversation, servers.list at start and at most every 5 minutes with a muted rule on, and a write of the log when something is logged (one per burst). It runs no timer while idle.
