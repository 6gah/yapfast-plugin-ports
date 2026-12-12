# Relationship Notifier

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Notifies you when a friend, group chat, or server removes you, and keeps a log of them you can open with /relationships. A port of Vencord's RelationshipNotifier.

**Port of** [RelationshipNotifier](https://github.com/Vendicated/Vencord/tree/main/src/plugins/relationshipNotifier) (Vencord, by nick, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Notices | Switch, off by default. Also show a notice at the top of your screen when removed (use this if you don't want to miss any notifications). |
| Offline Removals | Switch, on by default. Notify you when starting Yapfast if you were removed while offline. |
| Friends | Switch, on by default. Notify when a friend removes you |
| Friend Request Cancels | Switch, on by default. Notify when a friend request is cancelled |
| Servers | Switch, on by default. Notify when removed from a server |
| Groups | Switch, on by default. Notify when removed from a group chat |
| New Friends | Switch, off by default. Notify when someone becomes your friend |
| Friend Requests | Switch, off by default. Notify when a friend request arrives |
| Tell me with | A system notification / A toast in Yapfast / Both / Only the log (default: Both) |
| Log entries kept | integer, default 100 |

## Commands

- `/relationships`: Friends, requests, servers and groups you lost lately
- `/relationships-clear`: Forget the log

## Permissions

- `relationships.read`: sees friends being added and removed, friend requests, and who Discord ranks you closest to
- `people.read`: reads people's profiles
- `notifications`: shows notifications
- `storage`: keeps its own data
- `servers.read`: reads server details

## What differs from the original

- The notification is a Yapfast toast drawn as one of Yapfast's own list rows (Yapfast's frame already names the plugin, and the original's 4rem rounded picture is not drawn): the person's round avatar or the server's icon, 40 px, and the line; a click opens the person's profile. Or a system notification, or both, as you choose.
- Offline Removals tells, about 20 seconds after Yapfast starts, of the friends and servers you lost while it was closed. It can't tell of groups (a group chat can't be told from a DM in Yapfast's list) or of requests (Yapfast doesn't list them for plugins). Leaving a server or group yourself is told too: Yapfast's event doesn't say who left.
- Added: a log (/relationships, each change with its picture and the time of day, the newest 250 of Log entries kept), and optional notices for new friends and incoming requests.
