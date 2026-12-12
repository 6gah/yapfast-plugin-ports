# Wait For Slot

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Queue for a full voice channel: when someone leaves it and a spot is free, a notice offers you the spot, with a sound. Heads up: it downloads its notification sound from GitHub (raw.githubusercontent.com, Equicord's Equibored repository) when it starts, as the original does. A port of Equicord's WaitForSlot.

**Port of** [WaitForSlot](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/equicordplugins/waitForSlot) (Equicord, by omaw, prism, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Notification Sound | Switch, on by default. Play a sound when a slot becomes available. |
| Queue for any channel | Switch, off by default. The original queues for a full channel only (Join queue on one with a spot says so). On, any voice channel can be queued, and the notice comes when someone leaves it. |
| Show a notice when a slot opens | Switch, on by default. A toast under the banners with a Join button. Off keeps the queue but says nothing (the channel row still shows who is in it). |
| Keep waiting after a notice | Switch, off by default. The original forgets the queue once a slot opened. On keeps you queued until you join or choose the row again. |

## Permissions

- `servers.read`: reads server details
- `voice.read`: sees your calls
- `voice.control`: changes your microphone, speakers, their volumes and noise suppression, and can join or leave calls for you
- `audio.play`: plays sounds and speech
- `network`: connects to the sites it lists, and can have Discord open links to them as you
- hosts: `raw.githubusercontent.com`

## What differs from the original

- Checked against Yapfast's own features: Yapfast has no queue for a full voice channel, so the plugin is ported.
- The original knows a channel's user limit and whether it is full, shows Join queue only on a full channel you can't move people in, and when a slot opens joins by itself or shows a notice. Here the limit and who is in it come from rooms.get (host-r20): a menu row can't be hidden by a limit, so Join queue is on every voice channel, and on one that isn't full it says so instead of queueing (the Queue for any channel switch queues anyway); the notice comes when someone leaves and a spot is really free. The move-members permission isn't tested.
- Yapfast lets a plugin join a call only on a click, so the original's Join the channel immediately setting can't be done: the notice is a toast under the banners with a Join button, and Join asks Yapfast to join. The original also leaves the queue when the channel stops having a limit; here you leave it by choosing the row again, or it ends when the notice shows (Keep waiting after a notice keeps it).
- The original prompts to queue when you try to join a full channel; Yapfast's join can't be intercepted by a plugin, so that prompt isn't ported.
- The notification sound is the original's (Equibored's notification.mp3, downloaded when the plugin starts). It plays when the notice would show, whatever the notice setting, as in the original.

## Notes

- Downloads its notification sound from raw.githubusercontent.com (Equicord's Equibored repository) when it starts, as the original does; the network permission is for that host only. Yapfast plays an MP3 only in a build that has Discord's media stack.
