# I Remember You

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Locally saves everyone you've been communicating with (including servers), in case of loss: who wrote to you, where, how often and when you last saw them. Search it on the plugin's page, export it to a file, or clear it. Everything stays on this computer. A port of Equicord's IRememberYou. Similar: Implicit Relationships.

**Port of** [IRememberYou](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/iRememberYou) (Equicord, by zoodogood, keircn, tt, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Only remember people in direct messages | Switch, off by default |
| Remember conversations and servers too | Switch, on by default |
| Remember bots | Switch, off by default |
| Most people kept | integer, default 3000. The longest-unseen go first. |

## Commands

- `/remember search?`: Look someone up in what you remember
- `/remember-forget`: Forget everything this plugin remembers

## Permissions

- `messages.read`: reads your messages
- `servers.read`: reads server details
- `storage`: keeps its own data
- `files.save`: saves files where you choose
- `clipboard.write`: copy text to your clipboard when you click something in it

## What differs from the original

- Yapfast can't read your servers' member lists or your server list, so the original's "every member of every server you are in" isn't possible: this remembers the people who write in what you open or receive, and the conversations.
- Saved a few seconds after something changes, and when the plugin goes to sleep.
- Export writes a JSON file where you choose.
- Each person is listed once, under the server (or dm) they were last seen in, and has no (owner) mark: the original lists someone under every server it found them in.
- Plugin pages have no right-click menu, so the original's Copy User ID, View Profile and Copy Server ID menus aren't there, and a row is one button: a click anywhere on it copies the ID, and View Profile (the original's avatar click) is the profile button at the row's end.
- The page is the plugin's own settings page, not a Settings tab of its own, and also carries the port's Export, Forget everything and settings.
