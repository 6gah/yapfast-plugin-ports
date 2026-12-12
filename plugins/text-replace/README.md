# Text Replace

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Find-and-replace rules on what you send: plain words or regular expressions, case and whole-word switches, rules that apply only when a message says something, and code and links left alone. A port of Vencord's TextReplace.

**Port of** [TextReplace](https://github.com/Vendicated/Vencord/tree/main/src/plugins/textReplace) (Vencord, by AutumnVN, TheKodeToad, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Rules | A list: Name, Find, Replace with, Regular expression, Match case, Whole words only, Only if the message includes, On. Applied top to bottom; each rule sees what the one above it made. For example, find brb and replace it with be right back. |
| Apply to edits too | Switch, on by default |
| Leave code alone | Switch, on by default. Inline code and code blocks are sent as you wrote them. |
| Leave links alone | Switch, on by default |
| Don't replace in DMs | Switch, off by default |

## Commands

- `/replace-test text`: Show what your rules would make of some text, without sending it

## Permissions

- `messages.intercept`: can change what you send
- `files.save`: saves files where you choose

## What differs from the original

- One list instead of Vencord's two (string rules and regex rules): each rule has a Regular expression switch, and Export JSON writes Vencord's two lists back out.
- Added: Match case, Whole words only, Leave code alone, Leave links alone, Don't replace in DMs, and the /replace-test dry run beside the page's Test rules.
- Regular expressions are Rust's regex-lite syntax, close to JavaScript's: `$1` or `${1}` for groups, no lookaround.
- The rule list has no search field (Vencord's Search for a rule): Yapfast's list setting draws none. Import JSON is still to come.
