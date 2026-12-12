# Status While Active

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Changes your online status while you are in a voice call and puts it back when you leave. Pick the status to use in a call, such as Do Not Disturb. A port of Equicord's StatusWhileActive.

**Port of** [StatusWhileActive](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/statusWhileActive.desktop) (Equicord, by smuki, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Status to set while in a voice channel | Online / Idle / Do Not Disturb / Invisible (default: Do Not Disturb) |

## Permissions

- `voice.read`: sees your calls
- `presence.write`: changes your status
- `storage`: keeps its own data

## What differs from the original

- The status you had is kept in storage, so it is put back even if the plugin was put to sleep during a long call.
