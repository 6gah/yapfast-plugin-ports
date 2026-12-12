# Ignore Calls

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Calls from chosen people or group chats don't ring or notify, for now or for good; an incoming call from anyone else gets an Ignore button. The conversation still shows the call, so you can join it. A port of Equicord's IgnoreCalls.

**Port of** [IgnoreCalls](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/equicordplugins/ignoreCalls) (Equicord, by TheArmagan, thororen, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| An Ignore button on an incoming call | Switch, on by default. A toast names who is calling, with Ignore: that call goes quiet, as the original's button under the call does. |
| Ignore keeps the conversation quiet for (seconds) | integer, default 60. How long after Ignore that conversation's calls stay quiet before they ring again. |
| Decline ignored calls | Switch, off by default. The original lets an ignored call ring out for the caller. On, the call is declined at once, which the caller sees. |
| Say when a call was ignored | Switch, on by default. A short toast naming who called. |

## Permissions

- `voice.read`: sees your calls
- `voice.control`: changes your microphone, speakers, their volumes and noise suppression, and can join or leave calls for you
- `servers.read`: reads server details
- `storage`: keeps its own data

## What differs from the original

- Checked against Yapfast's own features: Settings > Notifications has no per-conversation call setting and Yapfast's DM menu has no Ignore calls row (Discord's own call mute is Mute conversation, which also mutes messages), so the plugin is ported.
- The original takes the ringing out of Discord's CALL_UPDATE for a DM or group on its lists. Here voice.ignore_call (host-r20) keeps a conversation's calls from ringing or notifying on this device while Yapfast runs; the conversation still shows the call, so it can be joined, as the original leaves it. The for-good list is kept by the plugin and set again at each start.
- The original's two rows are in a person's menu and a group chat's; Yapfast's person menu has no DM to name, so the rows are in the conversation's own menu (right-click the DM or group chat in the list). The list of people is not a typed string of IDs: the page lists the conversations by name with Remove, and adds one from a picker of the sidebar's DMs and groups; the original's list is not imported.
- The original's Ignore button sits under the incoming call. A plugin can't draw on the call itself, so call_incoming brings a toast naming the caller with Ignore, which keeps that conversation quiet for a set time (the original's button quiets that one ring).
- Added: how long Ignore quiets a conversation, Decline ignored calls (the original never declines), and Say when a call was ignored.
