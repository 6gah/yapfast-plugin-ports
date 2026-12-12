# One Ping Per DM

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

After the first message of a DM you haven't read, the rest of that conversation's messages stay quiet (no sound, no pop-up) until you open it. Choose user DMs, group DMs or both, whether mentions and @everyone still ping, how long a conversation stays quiet, and people who always ping. A port of Vencord's and Equicord's OnePingPerDM.

**Port of** [OnePingPerDM](https://github.com/Vendicated/Vencord/tree/ff5810de5ac334c912321d7528d6d923d28c2db5/src/plugins/onePingPerDM) (Vencord, by ProffDea, GPL-3.0-or-later); [OnePingPerDM](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/plugins/onePingPerDM) (Equicord, by ProffDea, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Which DMs get one ping | Both / User DMs / Group DMs (default: Both). The rest of a conversation of this kind stays quiet until you open it. Messages in servers are never touched. |
| Still ping for @mentions | Switch, off by default. A message that mentions you (or replies to you with a ping) always makes its sound. |
| Still ping for @everyone and @here in group DMs | Switch, off by default. Judged by the words @everyone or @here in a group DM message that mentions you. |
| Ping again after (minutes) | integer, default 0. Yapfast can't tell when you read a conversation on another device, so a conversation also pings again this long after its last ping. 0 waits until you open it here. |

## Permissions

- `notifications.intercept`: sees your notifications about messages and can change them, add buttons to them, keep them back or show them through Do Not Disturb
- `storage`: keeps its own data
- `servers.read`: reads server details
- `people.read`: reads people's profiles

## What differs from the original

- Checked against Yapfast's own settings (Settings > Notifications: desktop notifications on or off, show what messages say; per-server and per-channel mute): none of them limits a DM conversation to one ping, so the whole plugin is ported.
- Yapfast can't read Discord's read state, so the plugin keeps its own record: the first notification of a DM conversation pings, the rest are kept back (no pop-up and no message sound: Yapfast plays the sound only for a notification that is shown), and the record of a conversation is dropped when you open it. A conversation you have on screen is treated as read as its messages come only while the Yapfast window has focus (a DM left open in a background window still pings once, as Discord's read state does not mark it read); coming back to the window drops that conversation's record. Reading it on another device doesn't reset it here; the added setting 'Ping again after (minutes)' (0 = only when opened here) covers that.
- A user DM and a group DM are told apart by Yapfast's notification title ('Ann' against 'Ann in <group name>'), and a group @everyone or @here by those words in the message text of a message that mentions you, since the notification doesn't carry the message's mention flags. A mention in a user DM is a message that mentions or replies to you.
- Equicord's list of user ids that are never limited is a list picked by name with avatars (or added from a person's menu, 'Always ping for this person'), not typed ids, and needs no restart. Equicord's 'always play the sound' option is not ported: Yapfast's message sound is part of the notification and follows it, and there is no host call to play it alone (a notification's volume now exists (notification_pre_show volume, host-r19) but a kept-back notification is not shown at all, so it has no sound to turn down; needs-host-API: a sound for a kept-back notification, e.g. a notification_pre_show answer with a sound setting).
- A user DM and a group DM are told apart from the notification title, so a room the core does not know is read as a one-to-one DM (needs-host-API: notification_pre_show group (or room kind) and mention_everyone flags).
- Added: Ping again after (minutes), and the people list's menu row. The settings page has sections.
