# Toggle Video Bind

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Adds a key you choose for turning your camera on and off in a call, in Settings > Keybinds (Yapfast has one for mute and deafen but none for the camera). A port of Equicord's ToggleVideoBind.

**Port of** [ToggleVideoBind](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/equicordplugins/toggleVideoBind) (Equicord, by mochienya, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Say when the camera changes | Switch, off by default. A short toast saying the camera was turned on or off. |
| Say when you are not in a call | Switch, on by default. A toast when the key is pressed with no call to turn a camera on in. |

## Keybinds

- Toggle camera (Settings → Keybinds)

## Permissions

- `keybinds`: offers actions you can bind to keys; it never sees your keys
- `voice.read`: sees your calls
- `voice.control`: changes your microphone, speakers, their volumes and noise suppression, and can join or leave calls for you
- `voice.camera`: can turn on your camera in calls without asking you each time; you're asked the first time

## What differs from the original

- Checked: not built in (Yapfast's Keybinds page, docs/keybinds.md and the call dock have keys for mute, deafen and push to talk, none for the camera).
- The original listens for a typed key (a list of key codes) plus Ctrl, Shift and Alt settings on the whole page. Yapfast plugins never see keys: the port offers a Toggle camera action that starts on the original's Ctrl+Shift+X (bound once, the first time the plugin is on) and you change the keys in Settings > Keybinds (listed as Toggle Video Bind: Toggle camera). So the key, Ctrl, Shift and Alt settings are gone. Importing the original's settings keeps nothing for that reason.
- The original flips Discord's video-enabled flag even outside a call. Yapfast has no such flag: the key reads the call (voice.state) and turns the camera on or off in the call you are in (voice.set_camera). Outside a call it does nothing, and by default says so in a toast (a setting turns that off).
- Added: an optional toast saying the camera went on or off (off by default, as the original is silent).
- Uses voice.state (voice.read) and voice.set_camera (voice.camera to turn it on, voice.control to turn it off): two requests per key press, nothing otherwise; no polling or timers.
- Turning the camera on needs Yapfast's voice.camera permission, shown in red at install; the first time the key turns it on, Yapfast asks you once, and the answer is kept (Revoke on the plugin's page). The original runs inside Discord and asks nothing.
