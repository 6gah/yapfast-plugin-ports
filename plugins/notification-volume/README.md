# Notification Volume

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Set a separate volume for message notification sounds, as a share of the Notifications loudness set in Settings > Sounds, so they stop startling you. One slider for all of them, or a different one for direct messages, mentions and server messages, and only in the servers, channels and DMs you pick. A port of Vencord's and Equicord's NotificationVolume. Yapfast has part of this built in (Settings > Sounds: Event volume, and Adjust each sound with A message and A mention); this port adds a separate volume for direct messages, mentions and server messages, and limits it to the servers, channels and DMs you pick.

**Port of** [NotificationVolume](https://github.com/Vendicated/Vencord/tree/ff5810de5ac334c912321d7528d6d923d28c2db5/src/plugins/notificationVolume) (Vencord, by philipbry, GPL-3.0-or-later); [NotificationVolume](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/plugins/notificationVolume) (Equicord, by philipbry, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Volume | heading |
| Notification volume | slider, default 100. How loud a message notification's sound plays, in percent of what Settings > Sounds says (it multiplies with that page's Event volume and each sound's own volume). 100 leaves it as it is, 0 mutes the sound and keeps the pop-up. |
| Different volumes | heading |
| A volume for each kind of message | Switch, off by default. Direct messages, mentions and server messages get their own sliders. A message that mentions you uses the mentions slider, in a server or a DM. |
| Direct messages | slider, default 100. Percent for a message in a DM or group chat that doesn't mention you. |
| Mentions and replies | slider, default 100. Percent for a message that mentions you (@you, @everyone, a reply to you), anywhere. |
| Server messages | slider, default 100. Percent for a message in a server that doesn't mention you. |

## Permissions

- `notifications.intercept`: sees your notifications about messages and can change them, add buttons to them, keep them back or show them through Do Not Disturb
- `servers.read`: reads server details
- `storage`: keeps its own data

## What differs from the original

- PARTLY BUILT IN: Settings > Sounds already has Event volume (0 to 200, for every sound) and Adjust each sound, which sets A message and A mention separately. This plugin multiplies with them: its percent is a share of whatever that page gives the sound, so the original's single slider works, and the extras (a different volume for DMs, mentions and server messages, and only in the servers, channels and DMs you pick) are what the Sounds page doesn't have.
- The original scales every in-app sound (call tones, mute and unmute, messages) with one slider because it patches Discord's sound player. Yapfast lets a plugin set the volume of a message notification's sound only (notification_pre_show answer volume, 0 to 100), so call and mute sounds stay under Settings > Sounds.
- The slider only lowers: 100 is as loud as the Sounds page says, there is no boost past it. A notification Yapfast already holds back, or shows quietly, is left as it is. Added: a volume per kind (DMs, mentions, server messages) and a where-it-works scope with server and channel pickers.
