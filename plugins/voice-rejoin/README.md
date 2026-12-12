# Voice Rejoin

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

After Yapfast starts again, offers to rejoin the call you were in when it closed. A port of Equicord's VoiceRejoin.

**Port of** [VoiceRejoin](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/equicordplugins/voiceRejoin) (Equicord, by omaw, keircn, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Delay before offering | slider, default 2. Seconds to wait after signing in before the offer shows. |
| Rejoin timeout | slider, default 30. Don't offer after this many seconds have passed since you were last in the call. |
| Prevent reconnect if call ended | None / DMs only / Servers only / DMs and Servers (default: DMs and Servers). Don't offer when the call has ended or the voice channel is empty or doesn't exist. |
| Only apply to DMs | Switch, off by default. Calls in servers are never offered again. |

## Permissions

- `people.read`: reads people's profiles
- `servers.read`: reads server details
- `storage`: keeps its own data
- `voice.read`: sees your calls
- `voice.control`: changes your microphone, speakers, their volumes and noise suppression, and can join or leave calls for you

## What differs from the original

- Checked against Yapfast's own features: Yapfast doesn't rejoin a call when it starts again (a call ends with the process, and no setting or doc says otherwise), so the whole plugin is ported.
- The original joins the call by itself after the delay. Yapfast lets a plugin join a call only on a click (voice.join needs a recent user gesture), so a toast under the banners, Rejoin <call>? with a Join button, offers it after the delay; one click joins. Nothing else changes: the timeout, the call-ended test and Only apply to DMs decide whether the offer shows.
- The original keeps the call in its datastore at each voice-state change and ends the session when you leave; here the call, the time and whether you were in it are kept in the plugin's own storage the same way, and a call you left yourself while Yapfast ran isn't offered next time.
- Whether the call has others in it is read from the sidebar's list of who is in a voice channel (rooms.get), as the original reads the voice state store.
