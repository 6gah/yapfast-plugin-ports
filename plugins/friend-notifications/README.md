# Friend Notifications

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Tells you when the people you pick come online, go idle, go do-not-disturb or go offline, as a system notification, a toast or both, with your own words. Pick people from their menu or list their IDs in settings. A port of BetterDiscord's FriendNotifications.

**Port of** [FriendNotifications](https://betterdiscord.app/plugin/FriendNotifications) (BetterDiscord, by DevilBro, see the original). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Friends wherever they are | Switch, on by default. Off, only people in the conversation on screen are told about. |
| Everyone, not only the people listed | Switch, off by default. Noisy in a big server. |
| Online | Switch, on by default |
| Idle | Switch, off by default |
| Do Not Disturb | Switch, off by default |
| Offline | Switch, on by default |
| Tell me with | A system notification / A toast in Yapfast / Both (default: Both) |
| Message | string, default $user changed status to '$status'. $user is their name and $status their new status ({user} and {status} work too). |
| Online message | string. Empty uses Message. |
| Idle message | string. Empty uses Message. |
| Do Not Disturb message | string. Empty uses Message. |
| Offline message | string. Empty uses Message. |
| Adds the Timestamp | Switch, off by default. The time of the change before the line. |
| Quiet time per person | integer, default 60. Seconds before the same person is told about again. |
| Toast time | integer, default 5. Seconds a toast stays on screen. |
| People | A list: User ID, Name to use, On. Kept for older versions: moved once into People on the plugin's page. |

## Commands

- `/friend-notifications`: Open the timelog of status changes, and who you observe

## Permissions

- `people.read`: reads people's profiles
- `notifications`: shows notifications
- `storage`: keeps its own data

## What differs from the original

- Friends are heard about wherever they are; anyone else only while they're in the conversation on screen.
- One set of statuses, one message and one way of telling (toast, desktop or both) for everyone, rather than a toast or desktop choice per person and status, and no message or sound per status; playing, listening, streaming, screensharing, mobile and custom status changes aren't told (Yapfast's presence event says only the status). Not here either: Does not notify you when you are in DnD Status (no read of your own status), the toast's position and time (Yapfast places a plugin's toast), Opens the DM when you click a Notification and Checks Users every X Seconds (Yapfast tells of changes as they come).
- The timelog is the /friend-notifications command, with the time of day; there is no online friends counter in the server list.
- Added: notify about everyone, and a quiet time per person; a person's menu adds or removes them.
- People are picked by name with their avatars (from your friends, the open conversation's members and the people seen), or added from a person's menu, not typed as ids; older versions' rows and menu picks are moved into the list once. The message takes BetterDiscord's $user and $status ({user} and {status} work too), and Adds the Timestamp puts the time before it.
- The toast's line is plain text: the name and the status aren't bold as in the original's (a quote round $user or $status goes, as the original's). The timelog shows the time of day under each line rather than the date and time in a column before it.
- Added Toast time (FriendNotifications' seconds a toast stays), 5 by default; the toast is one of Yapfast's corner toasts with the person's avatar and, with the timestamp on, the time small under the line.
