# Clean Channel Name

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Removes emoji and decoration from channel and category names in the sidebar, so 🔥┃general-chat・✨ reads general-chat. Leave chosen channels alone with a menu row, and choose what gets cleaned. Only the name the sidebar shows changes. A port of Equicord's CleanChannelName.

**Port of** [CleanChannelName](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/equicordplugins/cleanChannelName) (Equicord, by AutumnVN, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| What to clean | heading |
| Emoji and symbols | Switch, on by default. Pictures such as 🔥 or ✨, with the line or dot beside them. |
| Separator marks | Switch, on by default. Vertical bars and other marks that are not letters (┃ ・ ︱) become a dash. |
| Small capitals and fancy letters | Switch, on by default. ᴄʜᴀᴛ and 𝐜𝐡𝐚𝐭 and ｃｈａｔ read as chat. |
| Category names too | Switch, on by default. The original cleans every channel Discord names, categories included. |
| Group chat names | Switch, off by default. Group DM names with emoji in them. A one-to-one DM is never touched. |

## Permissions

- `servers.read`: reads server details
- `channels.decorate`: marks, explains or hides rows in your channel list, the people in voice channels and the room in split view, and hears rows you drag beside the conversation
- `ui.modify`: can change Yapfast's interface
- `storage`: keeps its own data

## What differs from the original

- The original changes the channel's name everywhere Discord reads it. Yapfast lets a plugin show another name for a row of the channel list (and a category by its id), so only the sidebar changes; the channel's header, mentions, the quick switcher and search keep the real name. A one-to-one DM is never renamed.
- The cleaning is the original's: letters in fancy styles (small capitals, fullwidth, mathematical) turn plain, emoji and the one mark beside each go, bars and other symbols that are not letters become a dash (a space in a voice channel's name), dashes collapse and trim, and a name with nothing left stays as it was. Yapfast has no Unicode tables in a plugin, so letters, emoji and styles are matched by ranges (every alphabetic character of any script stays).
- Reverting while you edit the channel is not there (no channel-settings event). Keep Original Name is a menu row on a channel or thread that adds it to a list on the plugin's page, where a picker adds and removes channels or whole servers by name and picture; the original keeps a comma separated list of ids. Added: switches for emoji, separator marks, fancy letters, categories and group chats, and an everywhere-except / only-in list.
- The sidebar's list is read when the plugin starts, when you open a room and when its settings change; the rooms of a server you have not opened yet are named when you open it.
