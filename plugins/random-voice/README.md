# Random Voice

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Adds a button near mute that joins a random voice channel with people in it, and a keybind. A port of Equicord's RandomVoice.

**Port of** [RandomVoice](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/equicordplugins/randomVoice) (Equicord, by xijexo, omaw, thororen, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Servers searched | All my servers / Only the servers picked / All but the servers picked (default: All my servers). Which servers the button looks in. Direct message calls are never picked. |
| Servers | server |
| People in the channel | More than / Less than / Equal to (default: More than). Compare the number of people already in a channel with the amount below. |
| Amount of users | slider, default 3 |
| Spaces left in the channel | More than / Less than / Equal to (default: More than). Compare the spots still free (the channel's limit less the people in it; a channel with no limit counts as 99) with the amount below. |
| Amount of spaces | slider, default 3 |
| The channel's user limit | More than / Less than / Equal to (default: More than). Compare the channel's own limit (99 when it has none) with the amount below. |
| Voice channel limit | slider, default 5 |
| Prioritize friends | Switch, off by default. Prefer channels with your friends in them when possible. |
| Avoid stage channels | Switch, off by default. Avoids joining a stage channel. |
| Avoid AFK channels | Switch, off by default. Avoids joining a server's AFK voice channel. |
| Camera on | Switch, off by default. Search for users with their camera on. |
| Streaming | Switch, off by default. Search for users who are streaming. |
| Muted | Switch, off by default. Search for users who are muted. |
| Deafened | Switch, off by default. Search for users who are deafened. |
| Include channels with those users | Switch, off by default. Only channels with someone who has every state above switched on. |
| Avoid channels with those users | Switch, off by default. Skip channels with someone who has every state above switched on. |
| Open the voice channel | Switch, off by default. Also shows the channel's own page when the call is joining. |
| Mute on join | Switch, off by default. Mutes your microphone once the call is joined, as the Mute button does. |
| Deafen on join | Switch, off by default. Deafens you once the call is joined (which mutes as well). |
| Turn on the camera | Switch, off by default. Switches your camera on once the call is joined. |
| Start sharing the screen | Switch, off by default. Starts Go Live in the call you joined, with the source chosen last. This can show other people what is on your screen. |
| Find another call when it empties | Switch, off by default. When everyone else leaves the call you are in, offers to find a random one. |
| Say where it joined | Switch, off by default. A short notice with the channel's name. |

## Keybinds

- Join a random voice channel (Settings → Keybinds)

## Permissions

- `keybinds`: offers actions you can bind to keys; it never sees your keys
- `people.read`: reads people's profiles
- `relationships.read`: sees friends being added and removed, friend requests, and who Discord ranks you closest to
- `servers.read`: reads server details
- `voice.read`: sees your calls
- `voice.control`: changes your microphone, speakers, their volumes and noise suppression, and can join or leave calls for you
- `voice.camera`: can turn on your camera in calls without asking you each time; you're asked the first time
- `voice.screen`: can share your screen or a window in calls without asking you each time; you're asked the first time

## What differs from the original

- Checked against Yapfast's own features: Yapfast has no way to join a random call (Settings > Voice only has join muted and the devices), so the whole plugin is ported.
- The original's button sits by mute in the user area and its right-click opens a menu. Here the button is on the account panel at the sidebar's foot (a shuffle icon), a second button beside it (the settings icon) opens that menu as a dialog (servers, state filters, user amount, join settings), and the same settings are on the plugin's page. A plugin's button can't take a right-click.
- The keybind is Yapfast's own: Settings > Keybinds lists Random Voice: Join a random voice channel, with no key until the person binds one (the original's is off until its switch is on, with its own key recorder, Ctrl+Shift+R to start with).
- Servers: the original keeps a slash-separated string of server IDs with Select All and Reset in its menu. Here the servers are picked by name and icon with a mode (all, only the ones picked, all but the ones picked), in the page and in the dialog; the original's list is not imported.
- The original's Spaces left and Voice limit filters read a voice channel's user limit (rooms.list user_limit, host-r20; a channel with no limit counts as 99, as the original reckons), with the same comparisons and defaults.
- The original's Auto mute and Auto deafen mute or deafen this account once the call is joined (voice.set muted/deafened, host-r20); Settings > Voice's own Join muted still applies on top.
- The original's Avoid stage channels skips stage channels (rooms.list kind, host-r20). The channel's View and Connect permissions are not tested; the sidebar only lists channels the account sees, and Discord refuses a join it can't make.
- Yapfast lets a plugin join a call only on a click or a keybind, so the original's Leave when empty (which finds another call by itself) shows a notice with a Find one button when everyone else leaves, and one click joins.
- The channels searched are those the sidebar lists with people in them, as the original's voice-state search finds them; AFK channels are known from the server's details, one lookup per server the first time.
- Auto stream starts Go Live with the source chosen last (Yapfast's own picker decides in a Wayland session); the original takes the first screen. Auto camera and Auto stream wait up to 12 seconds for the call to connect, as the original waits 4.
- Added: Say where it joined (a short notice), and Open the voice channel keeps the original's Auto navigate.
- Auto camera needs Yapfast's voice.camera permission and Auto stream its voice.screen, both shown in red at install; the first time each runs, Yapfast asks you once, and the answer is kept (Revoke on the plugin's page).
