# Voice Messages

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

A Record button beside the composer, and a keybind, that record your microphone and send it as a real Discord voice message with its waveform and length, straight away or after you confirm. A port of Vencord's and BetterDiscord's VoiceMessages.

**Port of** [VoiceMessages](https://github.com/Vendicated/Vencord/tree/main/src/plugins/voiceMessages) (Vencord, by Ven, Vap, Nickyux, GPL-3.0-or-later); [VoiceMessages](https://betterdiscord.app/plugin/VoiceMessages) (BetterDiscord, see the original). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Longest recording, in seconds | integer, default 120 |
| Ask before sending | Switch, on by default. Off: a recording is sent the moment it stops. |
| Show the Record button beside the composer | Switch, on by default |

## Keybinds

- Start or stop a voice message (Settings → Keybinds)

## Permissions

- `microphone`: records your microphone when it asks: you're asked the first time, and a red bar shows while it does, with Stop
- `messages.send`: can send messages as you
- `keybinds`: offers actions you can bind to keys; it never sees your keys
- `servers.read`: reads server details

## What differs from the original

- No listening back before sending: the confirmation shows the length. No uploading an audio file as a voice message.
- Yapfast asks you the first time the plugin uses the microphone, and shows its own red bar with Stop while it records.
- Vencord's Noise Suppression and Echo Cancellation switches aren't here: a plugin's recording can't ask the microphone for either. BetterDiscord's Voice Download button on voice messages isn't either: a plugin can't add a button to a message's attachment.
