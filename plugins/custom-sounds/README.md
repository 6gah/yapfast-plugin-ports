# Custom Sounds

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Replaces Discord's sounds with ones you pick, each with its own volume: switch a sound on, keep it at its own sound with a volume of its own, or upload a file of yours for it. Like the original, nothing changes until you switch one on. Import and Export read and write the original's settings file. A port of Equicord's CustomSounds and BetterDiscord's NotificationSounds.

**Port of** [CustomSounds](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/customSounds) (Equicord, by ScattrdBlade, TheKodeToad, GPL-3.0-or-later); [NotificationSounds](https://betterdiscord.app/plugin/NotificationSounds) (BetterDiscord, by DevilBro, see the original). Re-implemented from the original's behaviour; no code of it is used.

## Permissions

- `sounds.replace`: replaces Yapfast's sounds with its own, and sets how loud they play
- `audio.play`: plays sounds and speech
- `files.open`: reads files you pick for it
- `files.save`: saves files where you choose
- `storage`: keeps its own data

## What differs from the original

- Yapfast plays twelve sounds of its own, not Discord's recordings, so the list is those twelve under Discord's names (Message stands for Message 1, 2 and 3, Mention for Mention 1, 2 and 3); the original's other sounds (activities, calls ringing, clips, DDR, Poggermode and the rest) have no Yapfast sound to replace.
- Sound source offers Default and Custom: the original's other choices are a sound's Halloween and winter recordings, which Yapfast doesn't have. Its Soundpack choice isn't here either: Yapfast's Settings > Sounds picks its own sound set.
- A custom file is a WAV, Ogg or MP3 up to 744 KB (what Yapfast takes inside one call, since the plugin hands its files over again each time it starts); Yapfast plays its first 10 seconds. The original also takes M4A, FLAC, AAC, WebM and WMA.
- There is no Stop button: Yapfast has no call to stop a plugin's sound early.
- Debug writes to the plugin's log instead of the browser console.
- NotificationSounds' own volume per sound and its muting while Do Not Disturb, streaming or invisible aren't here; the volume of each sound is CustomSounds' own.
