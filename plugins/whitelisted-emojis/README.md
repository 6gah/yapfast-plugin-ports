# Whitelisted Emojis

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Adds the ability to disable all emojis in the :emoji suggestions except for a whitelisted set: custom emoji picked from your servers' (one by one or a whole server at once) and Unicode emoji picked from a set or typed in. Right-click a reaction or a server to add or remove its emoji; export and import the list. A port of Equicord's WhitelistedEmojis. Similar: Picker: Emoji.

**Port of** [WhitelistedEmojis](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/whitelistedEmojis) (Equicord, by creations, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Default Emojis | Switch, on by default. Hide default Unicode emojis from the emoji suggestions unless whitelisted. Yapfast cannot filter these yet: it suggests all of them. |
| Server Emojis | Switch, on by default. Hide custom server emojis from the emoji suggestions unless whitelisted. The whitelisted ones are offered as the plugin's own suggestions. |
| Disable Toasts | Switch, off by default. Don't show toasts when adding or removing emojis. |
| Show Toasts | Switch, on by default. Kept for older versions: moved once into Disable Toasts. |

## Permissions

- `messages.read`: reads your messages
- `storage`: keeps its own data
- `servers.read`: reads server details
- `files.save`: saves files where you choose
- `files.open`: reads files you pick for it
- `ui.modify`: can change Yapfast's interface

## What differs from the original

- It filters the `:` emoji suggestions as the original does (queryEmojiResults), with the host's two options: Server Emojis sets the suggestions to Unicode only and offers the whitelisted custom emoji as the plugin's own suggestions (up to 512, shown after Yapfast's, ten at most). Default Emojis cannot filter yet: Yapfast has no option that allows only some Unicode emoji in the suggestions, so it suggests all of them (needs-host-API: ui.picker_options allow-list of emoji for the suggestions). The emoji picker and reactions are not filtered, as in the original.
- Added: the page can also add from your servers' custom emoji (one by one or a whole server at once) and from a set of common Unicode emoji or any you type or paste.
- Each whitelisted emoji is a row (picture, name, a small red Remove) in a grid of three, its Unicode ones showing the emoji as their name; the original's centred tiles (name over a 32 px emoji over Remove) in a 300 px scrolling box, and its groups folding shut on a click of their header, have no match.
- The menu rows are on a reaction's right-click (Add to or Remove from Whitelist, one row for both as Yapfast can't show the right one for the emoji) and a server's (Add All Guild Emojis, Remove All Guild Emojis); the expression picker's own menu has no plugin rows in Yapfast.
- Custom emoji match by id (the original matches by name), so a same-named emoji of another server is not offered.
- Added: Unicode and custom emoji are switched apart, and skin tones count as their emoji. The original's message-text hiding does not exist and is not offered.
- Import reads a JSON file through Yapfast's open dialog and replaces the list, as the original does; the export is in the original's shape so either reads the other's.
