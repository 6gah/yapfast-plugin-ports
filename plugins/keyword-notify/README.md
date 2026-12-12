# Keyword Notify

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Sends a notification if a given message matches certain keywords or regexes. Matches show as a toast you click to open the message, and /keyword-log lists them. A port of Equicord's KeywordNotify. Similar: Hop On, Message Notifier.

**Port of** [KeywordNotify](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/keywordNotify) (Equicord, by camila314, x3rt, benjas333, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Amount To Keep | integer, default 50. Amount of messages to keep in the log |
| Not for the conversation on screen | Switch, off by default |
| Also send a system notification | Switch, off by default |
| Keywords | A list: Keyword, Ignore Case, Ignore Bots, Whitelist, Blacklist, List priority (Advanced). Kept for older versions: moved once into the Keywords editor on the plugin's page. |

## Commands

- `/keyword-log`: List the last messages that matched your keywords

## Permissions

- `messages.read`: reads your messages
- `servers.read`: reads server details
- `notifications`: shows notifications
- `storage`: keeps its own data
- `people.read`: reads people's profiles

## What differs from the original

- Matches are shown as a toast (the author's avatar, their name and the channel, and the message; a click opens it) and listed by /keyword-log; the original marks them as mentions, so Discord notifies, and lists them in an extra Keywords tab of the inbox, which Yapfast has no place for.
- Regular expressions are Rust's regex-lite syntax: no lookaround. Only a message's text is matched, not its embeds, and only as it arrives, not when edited or loaded later.
- Added: not for the conversation on screen, and a system notification as well.
- Keywords is the original's editor on the plugin's page: one Keyword Entry at a time is open (the rest are one row each), with its pattern, Ignore Case, Ignore Bots, List priority, and a Whitelist and Blacklist of people, channels and servers picked by name with avatars and icons instead of one ID field per row. Entries of older versions (typed ids) are moved in once.
