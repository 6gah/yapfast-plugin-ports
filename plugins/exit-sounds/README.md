# Exit Sounds

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Plays a soundboard sound into the call as you disconnect from voice, so everyone there hears it, named by its server and sound ID as in the original, and stays quiet while you are deafened. Files of your own, several sounds, and per server and channel rules are added on top; those play on this computer. A port of Equicord's ExitSounds.

**Port of** [ExitSounds](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/exitSounds) (Equicord, by prism, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Server | server. Select the server containing the sound. |
| Sound ID | string. Enter the ID of the sound you want to play. |
| Volume | slider, default 70 |
| When several sounds are on | Pick one at random / Take turns, in order (default: Pick one at random) |
| Play it even when you leave deafened | Switch, off by default. The original stays quiet while you're deafened. |
| Also when you switch to another channel | Switch, off by default |
| Also when you leave a DM or group call | Switch, on by default |

## Permissions

- `voice.read`: sees your calls
- `audio.play`: plays sounds and speech
- `files.open`: reads files you pick for it
- `servers.read`: reads server details
- `storage`: keeps its own data
- `voice.control`: changes your microphone, speakers, their volumes and noise suppression, and can join or leave calls for you
- `voice.soundboard`: plays soundboard sounds into your calls, which everyone in the call hears

## What differs from the original

- Yapfast asks the plugin as you leave a call (its button, or a plugin's leave) and holds the call open until Discord took the sound, as the original awaits its request in disconnect(); Yapfast refuses the sound while you're deafened or muted by the server, or when the call's soundboard doesn't offer it (Discord's own sounds, the call's server's, and with Nitro your other servers').
- There is no Set as global exit sound row on soundboard sounds, because a plugin can't add a row to the soundboard's menu.
- Added, and working today: files of your own (WAV, Ogg or MP3 up to 744 KB and 10 seconds, what Yapfast plays for a plugin), several sounds at random or in turn, a sound or silence per server and per voice channel (picked from your servers and the calls you've been in), a volume for them, DM calls on or off, and a sound when you switch channels if you want one. Your files play on your own speakers only; the soundboard sound plays into the call only as you leave it, not when you switch channels.
- Like the original it stays quiet when you leave deafened, unless you turn that off (for your own files: Yapfast never sends the soundboard while you're deafened).
- A call that ends without you leaving it (you were moved or disconnected) plays your own files as Yapfast notices it ended; the soundboard sound can't go into a call you're no longer in.
