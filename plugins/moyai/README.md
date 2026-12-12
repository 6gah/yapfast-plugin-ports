# Moyai

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Plays a 🗿 sound effect whenever a moyai emoji is sent or reacted in your current channel, with its volume, its quality (Normal or HD), a pause between booms if you want one, and whether it plays while Yapfast is in the background. Heads up: it downloads the sound from GitHub (raw.githubusercontent.com, Equicord's Equibored repository) when it plays, as the original does. A port of Equicord's Moyai.

**Port of** [Moyai](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/moyai) (Equicord, by Megu, Nuckyz, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Volume | slider, default 50. Volume of the boom |
| Quality | Normal / HD (default: Normal). Quality of the 🗿🗿🗿 |
| Trigger when unfocused | Switch, on by default. Boom even when the window is unfocused |
| Ignore bots | Switch, on by default. Messages and reactions from bots make no boom |
| Ignore blocked | Switch, on by default. Ignore blocked users |
| Messages | Switch, on by default. Boom when a message has a moyai |
| Reactions | Switch, on by default. Boom when someone reacts with a moyai |
| Own messages | Switch, on by default. Boom for your own messages and reactions too |
| Current channel only | Switch, on by default. Only in the conversation on screen |
| Cooldown | integer, default 0. Seconds between sounds. 0 plays every one, as the original does. |

## Commands

- `/moyai`: Play the moyai sound

## Permissions

- `messages.read`: reads your messages
- `servers.read`: reads server details
- `audio.play`: plays sounds and speech
- `people.read`: reads people's profiles
- `network`: connects to the sites it lists, and can have Discord open links to them as you
- hosts: `raw.githubusercontent.com`

## What differs from the original

- Not here: the original also plays it when a moyai voice effect is used, which Yapfast doesn't tell plugins about.
- The original plays the sound from Equibored's moyai.mp3, or moyai.wav for HD. So does this, downloaded from raw.githubusercontent.com when it first plays and kept while Yapfast runs (the HD recording, 776,686 bytes, is kept by Yapfast and played from there). Yapfast plays an MP3 only in a build with Discord's media stack.
- Added: a pause between sounds (off by default), switches for messages, reactions, your own and bots, and a /moyai command that plays the sound.
- Its Volume is a 0 to 100 slider instead of 0 to 1.
- The 300 ms gap between the booms of one message is the original's; each message counts on its own.
- Ignore Blocked looks at who sent the message, and for a reaction at who reacted (the original looks at the message's author, which a reaction event doesn't name here).
- Volume defaults to 50 like the original's 0.5.

## Notes

- Downloads the sound from raw.githubusercontent.com (Equicord's Equibored repository) when it plays, as the original does; the network permission is for that host only. The recordings are not bundled.
