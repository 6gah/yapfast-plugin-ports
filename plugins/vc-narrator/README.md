# VC Narrator

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Says out loud, in your system's voice, who joins and leaves your voice call and who mutes, deafens, starts streaming or turns their camera on, with every line's words yours to change. A port of Vencord's VcNarrator.

**Port of** [VcNarrator](https://github.com/Vendicated/Vencord/tree/main/src/plugins/vcNarrator) (Vencord, by Ven, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Voice | string. One of your system's voices by name (spd-say -L, say -v '?', or Windows' voices). Empty is the default. |
| Volume | slider, default 100. Narrator Volume |
| Rate | slider, default 100. Narrator Speed, in percent of the voice's normal speed. |
| Say Own Name | Switch, off by default. Say own name |
| Latin Only | Switch, off by default. Strip non latin characters from names before saying them |
| Join Message | string, default {{USER}} joined. Join Message |
| Leave Message | string, default {{USER}} left. Leave Message |
| Move Message | string, default {{USER}} moved to {{CHANNEL}}. Move Message: when you switch to another channel. |
| Mute Message | string, default {{USER}} muted. Mute Message (only self for now) |
| Unmute Message | string, default {{USER}} unmuted. Unmute Message (only self for now) |
| Deafen Message | string, default {{USER}} deafened. Deafen Message (only self for now) |
| Undeafen Message | string, default {{USER}} undeafened. Undeafen Message (only self for now) |
| Your join message | string, default You joined {{CHANNEL}}. When you join a call. |
| Stream message | string, default {{USER}} started streaming |
| Camera message | string |
| Narrate what you do yourself | Switch, off by default. Your own streams and cameras too. Your own mutes and deafens are always said, as in the original. |
| Name for someone Yapfast can't name | string, default Someone |
| Most lines at once | integer, default 3. When many people join together, say how many instead. |

## Commands

- `/narrator-test`: Say a test line in the narrator's voice

## Permissions

- `voice.read`: sees your calls
- `audio.speak`: plays sounds and speech
- `people.read`: reads people's profiles

## What differs from the original

- The voice is your system's (spd-say, say, SAPI), chosen by name, with its speed and volume.
- Added: lines for streaming and cameras, a name for someone Yapfast can't name, and a count when many change at once.
- Voice is typed by name, not picked from Language and Voice lists: Yapfast doesn't tell plugins which voices the system has.
- Rate goes from 50 to 200 percent of the voice's speed, as far as Yapfast's speech goes, where the original's goes from a tenth to ten times.
- {{NICKNAME}} reads the same name as {{DISPLAY_NAME}}: Yapfast does not tell plugins your server nickname.
- Move Message is said when you switch channels; someone else leaving your call for another channel reads as leaving, since Yapfast tells plugins only about the call you're in.
- As in the original, your own lines say your name only with Say Own Name on.
