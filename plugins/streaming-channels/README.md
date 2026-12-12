# Streaming Channels

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Hides the channels and categories you mark while you are streaming: their rows leave the channel list and their messages are folded away (with Show Message to load one anyway), so nothing private shows on your stream. Mark a channel or category from its right-click menu. Choose what starts it (streaming, camera, any call, always) and what is hidden. A port of BetterDiscord's StreamingChannels.

**Port of** [StreamingChannels](https://github.com/zrodevkaan/BDPlugins/blob/eb4f7b00585efa0928fab1e26dffbba2cafd160e/Plugins/StreamingChannels/StreamingChannels.plugin.js) (BetterDiscord, by Kaan, see the original). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Hide while | I am streaming (Go Live) / Streaming or camera on / I am in any call / Always (to test your marks) (default: I am streaming (Go Live)). The original hides while you stream or have streamer mode on; Yapfast has no streamer mode. |
| Hide the channels in the list | Switch, on by default. Marked channels and the channels of marked categories leave the channel list. The open channel and your call's stay. |
| Hide their messages | Switch, on by default. The messages of a marked channel are folded away. |
| Leave a Show Message line | Switch, on by default. A muted line stands in for each hidden message with Show Message, as the original's Load Anyway; off hides them without a trace. |
| Say when a mark changes | Switch, on by default |

## Permissions

- `voice.read`: sees your calls
- `servers.read`: reads server details
- `messages.filter`: can hide messages from you
- `channels.decorate`: marks, explains or hides rows in your channel list, the people in voice channels and the room in split view, and hears rows you drag beside the conversation
- `storage`: keeps its own data

## What differs from the original

- Checked: not built in (no channel hiding while streaming anywhere in Settings, the sidebar or the voice panel).
- The original covers a marked channel with a full-screen "#name is hidden" page (Load Anyway, Unmark) and blurs the rows of a hidden category. Yapfast hides instead: the marked rows leave the channel list and the channel's messages fold into Yapfast's own muted "blocked message" line with Show Message (the original's Load Anyway, per message). The open channel's row and your call's stay in the list (Yapfast never hides those), so open a marked channel before you stream only if you want to keep it open; its messages are folded either way.
- The original starts when Discord's streamer mode is on or you are sharing a screen. Yapfast has no streamer mode, so the trigger is a setting: while you stream (Go Live), stream or have the camera on, are in any call, or always (to try your marks). The state is read from voice.state and the voice_state event.
- Marks are made from the channel's and the category's menus as in the original (a toggle there); here the row has no check mark, so a toast says Marked or Unmarked (a switch), and the plugin's page lists every mark with Unmark.
- Added: what starts it, hiding rows and messages separately, the Show Message line, and the page's lists.
- A category's channels are found from rooms.list's category id, read at start and whenever you open a channel.
