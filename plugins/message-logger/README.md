# Message Logger

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Keeps deleted messages on screen in the look you choose, remembers edits, and keeps deleted pictures. Log everything except a blocklist, or only an allowlist, of servers, channels, DMs and people, picked by name or from their menu. /logger opens a searchable, exportable log. A port of Vencord's MessageLogger, Equicord's MessageLoggerEnhanced and BetterDiscord's MessageLoggerV2. Similar: Message Logger Enhanced (running both logs every message twice, so use one).

**Port of** [MessageLogger](https://github.com/Vendicated/Vencord/tree/main/src/plugins/messageLogger) (Vencord, by rushii, Ven, AutumnVN, Nickyux, Kyuuhachi, sadan, f3tch, GPL-3.0-or-later); [MessageLoggerEnhanced](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/messageLoggerEnhanced) (Equicord, by Aria, keircn, GPL-3.0-or-later); [MessageLoggerV2](https://github.com/1Lighty/BetterDiscordPlugins/tree/master/Plugins/MessageLoggerV2) (BetterDiscord, by Lighty, MIT). Re-implemented from the original's behaviour; no code of it is used.

## Commands

- `/logger search?`: Open the log of deleted and edited messages
- `/logger-clear`: Forget everything the log holds

## Permissions

- `messages.read`: reads your messages
- `messages.retain`: keeps messages after they're deleted
- `messages.filter`: can hide messages from you
- `storage`: keeps its own data
- `files.save`: saves files where you choose
- `files.open`: reads files you pick for it
- `media.read`: reads attachments and pictures
- `servers.read`: reads server details
- `people.read`: reads people's profiles
- `notifications`: shows notifications

## What differs from the original

- Clear message history (Vencord's Clear Message History, on every message's menu) and Clear message log (Vencord's Clear Message Log, on a channel, thread or conversation menu) are here, in sentence case. Vencord shows the first only on a message with history, and its Toggle Deleted Highlight and Clear history popover button are not here: a menu row can't depend on a message's history, and a plugin has no popover button. Vencord also puts Clear Message Log on a person's menu; Yapfast's person menu names no conversation. Yapfast keeps a deleted row on screen itself and gives a plugin no call to drop it, so clearing hides the row (the plugin answers hide for it) rather than removing it from the view; it stays hidden across restarts until the plugin's record of 2000 deleted messages passes it.
- Settings follow Vencord MessageLogger's rows, words and order (Delete Style, Log Deletes, Collapse Deleted, Log Edits, Log Deleted Attachments, Inline Edits, Ignore Bots, Ignore Self, then Equicord's Ignore Self Edits), then sections: What is logged (Enhanced's and MessageLoggerV2's ignore rows and the lists), Saved logs (Enhanced's), Deleted look, Notifications, and Enhanced's Open Logs, Export Logs, Import Logs and Clear Logs.
- Vencord's Ignore Users, Channels and Guilds (typed ids) and Enhanced's whitelist are lists picked by name, with server icons and avatars, from the sidebar's conversations and the people seen, or from a right-click menu's Log or stop logging this (one row that flips it, with a toast saying which way); either everything except the lists, or only them.
- Delete Style is Red text or Red overlay as in Vencord; strikethrough, faded and a deleted tag can be added on top.
- Deleted messages are drawn by Yapfast in the look you choose (red text, a red ground, strikethrough, faded, a deleted tag, any together), or collapsed until you open them.
- Earlier versions of an edited message show inline, as a line under it, as a card, or only in the menu's Edit history, up to a number you set.
- The log window has Enhanced's Deleted, Edited and Ghost Pinged tabs, Filter Messages (under the tabs, as Enhanced's), Sort and Clear buttons (Sort on its own line above the Clear buttons: the window is narrower than Enhanced's) and Load More, but shows each message as a row (avatar, name, time, where) with its text, not as a full Discord message, and Clear Visible Logs clears what the filter shows in every tab: Yapfast doesn't tell a plugin which tab is open.
- Message Edit History's tabs are named Version 1, 2 … and Current rather than by time, open on the oldest, and show the newest eight.
- Deleted pictures and files are kept in the plugin's storage up to a size per file and a total you set, and saved from the log with Save it.
- Ignore Muted Guilds and Ignore Muted Channels follow what Yapfast said was muted when the plugin started or its page was last opened. Enhanced's Ignore Muted Categories isn't here: a channel doesn't say which category it is in.
- Import Logs reads a JSON file Export Logs wrote and adds the entries not already in the log; their kept files stay behind.
- Attachment sizes are in kilobytes up to 700 per file, not megabytes: the files are kept in the plugin's storage. Messages To Display At Once In Logs is cut shorter when the window's rows run out (a plugin's window holds 256 rows and cells).
- Not here: Equicord's Show Edit Diffs and Separated Diffs, Enhanced's Hide Message From Message Loggers (with its replacement text), Show Logs Button (the header's Open Logs button is always there: a plugin's header button can't be switched on and off), Cache Messages From Servers and Cache Limit (Yapfast hands the plugin every message), the image and log folders, and MessageLoggerV2's colours for deleted and edited messages (Yapfast's deleted look has no colour for a plugin to set), stream safety and per-DM toast choices.
- Not possible yet: restoring deleted messages after a restart (Yapfast keeps a deleted row while its conversation is loaded).

## Notes

- Yapfast hands over a deleted message as it was when it had it loaded, so deletions in conversations you weren't watching are logged too.
