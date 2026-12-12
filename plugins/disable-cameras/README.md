# Disable Cameras

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Hides other people's cameras in your calls, as if they had them off. It can also keep your own camera off: turn it off whenever it comes on, or only when you join a call. A port of Equicord's DisableCameras.

**Port of** [DisableCameras](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/equicordplugins/disableCameras) (Equicord, by Joona, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Keep my own camera off | Never, leave my camera alone / Always, the whole call / Only when joining a call (default: Never, leave my camera alone). Never leaves your camera alone, as the original does. Always turns it off whenever it comes on, for the whole call. Only when joining lets you turn it on yourself afterwards. |
| Seconds after joining | number, default 10. A camera that comes on this soon after you join a call is turned off, such as a video call's own camera. |
| Hide other people's cameras too | Switch, on by default. Other people's cameras stop showing in your calls, as if they had them off, which is what the original's patch does to every voice state. Off shows them as usual. |

## Permissions

- `voice.read`: sees your calls
- `voice.control`: changes your microphone, speakers, their volumes and noise suppression, and can join or leave calls for you

## What differs from the original

- The original patches the raw voice-state records Discord sends (`/\i\.self_video\|\|!1/g` becomes `false`, in the module that holds `.identifyStartTime))`), so every person's camera counts as off on your screen. Yapfast has no voice-state record to patch; 'Hide other people's cameras' does the same with voice.hide_video and is on to start with. The original does not touch your own camera.
- Added, off to start with: 'Keep my own camera off' turns your own camera off whenever it comes on, or only within a number of seconds after you join (voice.set_camera). It watches the call (voice_state), so the camera can flicker on for a moment before the host turns it off.
- Checked against Yapfast's own features (Settings > Voice & Video, docs/voice.md, the call dock): nothing hides other people's cameras, so the whole plugin is ported.
