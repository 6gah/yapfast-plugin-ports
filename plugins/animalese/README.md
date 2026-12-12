# Animalese

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Plays animal crossing animalese for every message that arrives in the conversation you have open (they yap a lot): each letter is said with Equicord's own Animalese voice samples, at the pitch, speed and volume you choose. Heads up: when it starts it downloads its 30 voice samples from GitHub (raw.githubusercontent.com, Equicord's Equibored repository), as the original does, and it plays a sound for every message, which gets noisy in a busy channel. A port of Equicord's Animalese.

**Port of** [Animalese](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/animalese) (Equicord, by Mocha, ryanamay, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Volume | slider, default 50. Volume of the animalese sound |
| Speed | slider, default 1. Speed of the animalese sound |
| Pitch | slider, default 1. Pitch multiplier |
| Message Length Limit | integer, default 50. Maximum length of message to process |
| Process Own Messages | Switch, on by default. Enable to yap your own messages too |
| Sound Quality | High / Medium / Low / Lowest (default: High). Quality of sound to use |

## Permissions

- `messages.read`: reads your messages
- `servers.read`: reads server details
- `audio.play`: plays sounds and speech
- `network`: connects to the sites it lists, and can have Discord open links to them as you
- hosts: `raw.githubusercontent.com`

## What differs from the original

- Yapfast plays at most ten seconds of a plugin's sound, so a babble longer than that is cut at ten seconds, and one over 512 KB (past about six seconds at pitch 1) is carried at a half or a third of its sample rate, which dulls its highest tones.
- Yapfast's sliders move in steps instead of sticking to the original's markers: Pitch in 0.05, Volume in 5 (out of 100, where the original's is 0 to 1) and Speed in 0.25; every marker of the original is one of the steps.

## Notes

- Like the original, it downloads the 30 samples of the chosen Sound Quality from Equicord's Equibored repository on GitHub when it starts, one after another, so a quality change takes effect the next time it starts; Lowest is the original's option, whose value is `low`, so it loads the Low samples.
