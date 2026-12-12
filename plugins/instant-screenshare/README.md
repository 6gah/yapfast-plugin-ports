# Instant Screenshare

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Starts a screenshare as soon as you join a call, or on a key of your own. Yapfast has no screen-picker setting to give it, so it shares what you picked last (on Wayland the system asks each time). A port of Equicord's InstantScreenshare. Similar: Shortcut Screenshare Screen.

**Port of** [InstantScreenshare](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/equicordplugins/instantScreenshare) (Equicord, by HAHALOSAH, thororen, mart, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Share my screen when I join a call | Switch, on by default. Off keeps the key below, but nothing starts by itself. On Wayland the system's own dialog opens each time to pick a screen or window. |
| What to share | The one you picked last / A screen / A window / A camera or capture card (default: The one you picked last). A whole screen, a window, or a camera or capture card. 'The one you picked last' leaves it to Yapfast's Go Live menu. |
| Name to look for | string. Part of the window's title or program name, or of the camera's name, any case. Empty takes the whole screen, or the first camera. |
| Include audio | As you used last / All sound / The shared window's program / None (default: As you used last). The share's sound. 'The shared window's program' only works when sharing a window. |
| Quality | The one you used last / 480p / 720p / 1080p / 1440p / Source (default: The one you used last). The size of the share when it starts this way. |
| Frames a second | number, default 0. 0 uses the rate you used last. |
| Use a key to start and stop a share | Switch, off by default. Bind it in Settings > Keybinds under Instant Screenshare: Start or stop a screenshare. The key starts a share when none is running and stops it when one is. While this is off, pressing the key only shows a reminder to turn it on. |

## Keybinds

- Start or stop a screenshare (Settings → Keybinds)
- Turn Instant Screenshare on or off (Settings → Keybinds)

## Permissions

- `keybinds`: offers actions you can bind to keys; it never sees your keys
- `servers.read`: reads server details
- `storage`: keeps its own data
- `voice.read`: sees your calls
- `voice.control`: changes your microphone, speakers, their volumes and noise suppression, and can join or leave calls for you
- `voice.screen`: can share your screen or a window in calls without asking you each time; you're asked the first time
- `voice.camera`: can turn on your camera in calls without asking you each time; you're asked the first time

## What differs from the original

- The original starts Discord's own stream with a source you pick in its settings (a screen, a window, or a camera or capture card). Here 'What to share' picks screen, window or camera and 'Name to look for' picks which by part of its title or name; 'Include audio' is All, the window's program, or none. On Wayland the system's own dialog still opens each time a share starts, whatever is named. 'The one you picked last' leaves it to Yapfast's Go Live menu.
- Auto mute and Auto deafen are left out: Yapfast has no call for muting or deafening your account (voice.set changes volumes and devices only). Settings > Voice & Video already has "Turn on your microphone when you join a call" (crates/yapfast-iced/src/settings/voice.rs:470) for joining muted. needs-host-API: voice.set_mute / voice.set_deafen
- "Only start with the keybind when Discord is focused" is left out: Yapfast's keybinds can run while another window has the focus (docs/keybinds.md, the Wayland portal and X11 sections), and plugins can't read whether Yapfast has the focus. needs-host-API: window focus state
- The original skips stage channels (the port does too, from rooms.list) and channels where you may not stream. Yapfast does not tell plugins your permission in a channel, so the port tries and shows a toast with Discord's or the host's reason when it is refused. needs-host-API: your permissions in a channel
- The original's keybind is a Discord keybind added to its Keybinds page and needs a restart; here it is a Yapfast keybind (Settings > Keybinds, "Instant Screenshare: Start or stop a screenshare") that works at once once the setting is on (pressed while it is off, it shows a toast saying so), and starts a share when none runs and stops it when one does.
- The original's Equicord Toolbox entry that turns the plugin on or off is a second keybind here ("Turn Instant Screenshare on or off", with a toast); the switch is also the first setting.
- Added: Quality (resolution and frame rate for the share it starts; 0 and "the one you used last" leave them to Yapfast) and "Where a share starts" (servers and channels, only these or all except these).
- Starts only once the call is connected, once per call until you leave it, and not for a call that was already up when the plugin started. Cost: one voice.go_live request per call you join, one voice.state read per key press, nothing else.
- Sharing needs Yapfast's voice.screen permission (voice.camera for a camera or capture card), shown in red at install; the first share asks you once, and the answer is kept (Revoke on the plugin's page). The original runs inside Discord and asks nothing.
