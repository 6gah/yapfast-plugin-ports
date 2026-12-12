# Write Uppercase

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Capitalises the first letter of every sentence in what you send, with a list of words to leave alone, and code and links untouched. A port of Equicord's WriteUpperCase and BetterDiscord's WriteUppercase.

**Port of** [WriteUpperCase](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/writeUpperCase) (Equicord, by Samwich, KrystalSkull, GPL-3.0-or-later); [WriteUppercase](https://betterdiscord.app/plugin/WriteUppercase) (BetterDiscord, by DevilBro, see the original). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Words to leave alone | string, default http, https, ok. Separated by commas. A sentence that starts with one of them keeps its first letter as you typed it. |
| Add a quick toggle to the message input | Switch, off by default. A button beside the composer turns it off or on in that conversation. |
| Normal messages | Switch, on by default. Capitalise what you send from the message box. |
| Edited messages | Switch, on by default. Capitalise a message you edit too. |
| Also capitalise after a line break | Switch, off by default |
| Leave code alone | Switch, on by default. Inline code and code blocks are sent as you wrote them. |

## Permissions

- `messages.intercept`: can change what you send
- `servers.read`: reads server details
- `storage`: keeps its own data

## What differs from the original

- Added: leave code alone (on) and also capitalise after a line break.
- Words to leave alone are matched at the start of a sentence without regard to case, as in the original.
- From BetterDiscord's WriteUppercase: the quick toggle (off or on per conversation; an Aa icon, selected while on), and Normal messages and Edited messages as switches. Its upload prompt and profile-popout quick message places aren't separate: Yapfast's send hook doesn't say which box a message came from, so Normal messages covers them.
