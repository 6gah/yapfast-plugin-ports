# Tone Indicators

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Spells out tone indicators like /srs, /j and /gen when you point at them in a message, with a list of your own. A port of Equicord's ToneIndicators.

**Port of** [ToneIndicators](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/toneIndicators) (Equicord, by justjxke, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Prefix | string, default /. Prefix character(s) for tone indicators. |
| Custom indicators | A list: Indicator (without the prefix), Meaning. Custom tone indicators, checked before the built-in list. |
| How indicators look | Italic / Bold / Highlighted / Unchanged (no hover) (default: Italic). The meaning shows on hover over each one. Yapfast has no way to add a hover without a style, so pick the quietest you like, or none for the line under the message alone. |
| Also list the meanings under the message | Switch, off by default |
| Explain the ones in your own messages too | Switch, on by default |

## Permissions

- `messages.read`: reads your messages

## What differs from the original

- Each indicator's meaning shows on hover over it, as the original's tooltip, but the indicator is drawn in italic (or bold, or highlighted, a setting): Yapfast can't put a hover on words without a style of some kind, while the original leaves them as they are. A line under the message listing the meanings is an option, and the only form with How indicators look set to Unchanged.
- Custom indicators are a list of rows instead of one line of jk=Joking; srs=Serious pairs. Added: leave your own messages unexplained.
