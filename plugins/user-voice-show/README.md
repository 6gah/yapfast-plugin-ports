# User Voice Show

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Shows an indicator when someone is in a voice channel or a call: beside their name in the member list and in chat, and a section on their profile with the channel, the server and who else is there. The icon follows muted, deafened, camera and streaming, and turns green when they are in your channel. It can also say how long they have been there (counted from when the plugin saw them arrive: Discord sends no join time). Servers and channels can be left out or picked. Yapfast already shows where someone is in voice on the DM list, the friends list, Active Now and the server list, so this draws nothing there and adds only the member list, messages and profile. A port of Vencord's and Equicord's UserVoiceShow and BetterDiscord's VoiceActivity.

**Port of** [UserVoiceShow](https://github.com/Vendicated/Vencord/tree/main/src/plugins/userVoiceShow) (Vencord, by Nuckyz, LordElias, GPL-3.0-or-later); [UserVoiceShow](https://github.com/Equicord/Equicord/tree/main/src/plugins/userVoiceShow) (Equicord, by Nuckyz, LordElias, omaw, GPL-3.0-or-later); [VoiceActivity](https://betterdiscord.app/plugin/VoiceActivity) (BetterDiscord, by Neodymium, see the original); [Time in voice (Yapfast)](https://github.com/yapfast/yapfast/pull/324) (Yapfast, by 6gah, see the pull request). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Profile section | Switch, on by default. Shows the voice channel someone is in on their profile and on the profile beside a DM. |
| Member list | Switch, on by default. Shows an icon beside the names of people who are in a voice channel. |
| Messages | Switch, on by default. Shows an icon after the author's name on their messages. |
| DM and group calls | Switch, on by default. Also shows people who are in a call with you or in a group, not only those in a server's voice channel. |
| Your own icon | Switch, on by default. Shows the icon for yourself too while you are in a voice channel. |
| Words beside the icon | Icon only / Channel name / Server and channel (default: Icon only). The icon alone, or the channel's name (or the server and the channel) after it. The tooltip on a message's icon says it all either way. |
| Show status icons | Switch, on by default. Changes the icon when they are muted, deafened or have their camera on; yellow when a server did it. |
| Show LIVE while streaming | Switch, on by default. Replaces the icon with LIVE while they share their screen. |
| Icon colour | Grey / Plain / Accent (default: Grey) |
| Current channel colour | Switch, on by default. Colours the icon when they are in the voice channel you are in. |
| Colour in your channel | Green / Accent / Yellow (default: Green) |
| Icon style | Plain / Faint ground / Solid ground (default: Plain). How the icon is drawn after a name: words and icon alone, on a faint ground, or on a solid one. |
| Others named on the profile | integer, default 5. How many of the people already in the channel the profile section names; 0 names none. |
| Time in voice | Switch, on by default. Says how long someone has been in their voice channel, from when this plugin saw them arrive (Discord sends no join time). |
| Time on the profile | Switch, on by default. Adds "In voice for 12m" to the profile section. |
| Time in the message tooltip | Switch, on by default. Adds "In voice for 12m" to the tooltip of the icon after an author's name. |
| Time in the member list | Switch, off by default. Writes the time after the icon in the member list (for example 12m). It is off by default since the list's marks have no tooltip and the time makes each row longer. |
| Time format | 12m, 1h 05m, 2d 3h / 12 minutes, 1 hour 5 minutes / 0:12, 1:05, 2d 3:07 (default: 12m, 1h 05m, 2d 3h). Yapfast's own wording, in words, or as hours and minutes. Times are to the minute. |
| Count people who were already there | Switch, off by default. People already in a channel when the plugin first looked have no join time. This counts them from that first look and says "at least". |
| Ignore options on menus | Switch, off by default. Adds Ignore in User Voice Show to the menus of voice channels and servers. It adds or takes off the list below. |
| How often to look | Every 10 seconds / Every 20 seconds / Every 30 seconds / Every minute / Every 2 minutes (default: Every 20 seconds). Yapfast has no event for other people joining or leaving a voice channel, so the sidebar's voice lists are read again at this pace, and when a call or a conversation changes. |

## Permissions

- `servers.read`: reads server details
- `voice.read`: sees your calls
- `people.read`: reads people's profiles
- `messages.read`: reads your messages
- `storage`: keeps its own data

## What differs from the original

- LIVE after a name in chat is accent, not the red it has in the member list: author badges can't take Yapfast's red (needs-host-API: danger tone on author badges).
- Yapfast already shows where someone is in voice on a DM's row and on the friends list (the channel they're in, a click goes to it), on Active Now (In a Voice Channel) and on the server list (a speaker on the server and its tooltip), so this port draws nothing on the DM list, the friends list or the server list. It adds only what Yapfast lacks: the icon beside names in the member list and after authors' names in chat, with the mute, deafen, camera and LIVE state, and a profile section with the channel, the server and who else is there. Yapfast's own DM and friends marks cover people in servers' voice channels only, so DM and group calls are still shown by this port in the member list, chat and profile of the conversation.
- The original's speaker sits beside a name in the member list, after the author's name in chat and in the profile popout. Yapfast draws a plugin's icon there as one of its own marks (an icon, optionally with the channel's name), saying which plugin put it there on hover; the member list's mark has no tooltip, so Words beside the icon can add the channel's name there, and a message's mark carries the tooltip (server and channel, what they are doing, who else is there).
- The profile popout's icon beside the name and BetterDiscord's profile section are one section on the profile: In a Voice Channel, the channel with the status icon, the server, what they are doing, who else is there (Others named on the profile), and View Channel / View Call. Vencord's double click to join and BetterDiscord's Join Channel / Join With Video need needs-host-API: voice.join (a plugin can't join a voice channel); the section and the user menu's Go to their voice channel open the channel's conversation instead.
- Vencord's tooltip with the other members' avatars is text on the profile section and the message tooltip: Yapfast gives a plugin only names for the people in a channel, never their pictures.
- BetterDiscord's DM Icons, Friends List Icons and Server Icons are not here: Yapfast draws its own marks on those lists (see above), and a plugin has no slot there anyway. A DM or group call shows on the profile, in chat and in the member list of the conversation (DM and group calls).
- Yapfast has no event for someone else joining or leaving a voice channel, so the sidebar's voice lists are read again every 20 seconds (How often to look: 10 seconds to 2 minutes), when you join or leave a call and when you open another conversation; an icon can be that late.
- Locked channels (Vencord shows a lock for a channel you can't connect to and hides ones you can't see unless ShowHiddenChannels is on) are not told apart: the sidebar lists only channels you can see and gives no connect permission, so every listed channel shows the speaker. BetterDiscord's Stage channel header and the group call's name are the conversation's name.
- BetterDiscord's LIVE text, status icons (muted, deafened, camera, server muted or deafened), current channel colour and Ignore menus are here: LIVE, Show status icons (a camera is the eye icon, a server's mute or deafen is yellow), Current channel colour (green by default, the colour is yours to choose), and Ignore in User Voice Show on a voice channel's and a server's menu. Ignore is a list of servers and channels picked by name that can also be an Only in these list.
- Yapfast's rooms.list answers at most 200 rooms, in the sidebar's order, so in an account with more rooms the voice channels of later servers are never seen and their people get no icon (needs-host-API: rooms.list { server } filter or offset, or a voice.channels call).
- Ignore in User Voice Show shows on voice channels' menus only, as BetterDiscord's does (the menu's voice test, host-r19).
- Added: Words beside the icon, Icon colour, Icon style (plain, faint ground or solid), Your own icon, DM and group calls, Others named on the profile, and How often to look.
- Time in voice is not in Vencord, Equicord or BetterDiscord: it follows Yapfast's own time in voice ("In voice for 12m", worded like Yapfast's own call lengths: <1m, 42m, 1h 05m, 2d 3h). The PR makes the time inside Yapfast, from the gateway's voice-state events: a person who arrives in a channel gets a join time, one who only changes state keeps it, and those already there when the session started have none; it shows as a tooltip on the people under a voice channel in the sidebar. A plugin can show it on the profile section (In voice for 12m), in the tooltip of the icon after an author's name and, if asked, after the icon in the member list; it cannot draw on the sidebar's voice rows (needs-host-API: a sidebar voice-row slot or tooltip).
- 'Since the plugin first saw them' differs from the PR: Discord sends no join time and rooms.list's voice entries (id, name, own, muted, deafened, server_muted, speaking, streaming, video, avatar) carry none, so the plugin compares each read of the sidebar with the one before. Someone new in a channel (or in a different one) has arrived as of that read, which is up to How often to look (default 20 s) later than they really did; anyone already there at the plugin's first look has no time, as in the PR, unless Count people who were already there says 'at least' from that first look. Plugin restarts, a failed read showing nobody, and joins and leaves between two reads lose or blur the time (the PR sees every event). needs-host-API: a join/leave event for other people's voice channels, or a joined_ms on rooms.list's voice entries (what would make the time exact and need no polling).
- Time in voice adds no calls: it uses the sidebar reads the plugin already makes, plus the app's clock once a read, and draws the surfaces again once a minute while a time is shown (one redecorate a minute at most). Settings added: Time in voice, Time on the profile, Time in the message tooltip, Time in the member list (off), Time format (12m / 12 minutes / 0:12) and Count people who were already there.
- Ignore options on menus starts off like VoiceActivity's Ignore setting.
