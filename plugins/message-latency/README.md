# Message Latency

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Marks a message that reached you more than a few seconds after it was sent, with how long it took, so a quiet connection or a slow Discord explains why a reply looks late. A port of Vencord's MessageLatency.

**Port of** [MessageLatency](https://github.com/Vendicated/Vencord/tree/main/src/plugins/messageLatency) (Vencord, by arHSM, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Latency | number, default 2. Threshold in seconds for latency indicator |
| Show the delay as | A badge on the author line / A line under the message / Both (default: A badge on the author line) |
| Show milliseconds | Switch, off by default |
| Mark your own messages | Switch, on by default. Off: don't add the indicator to your own messages (the original's Ignore self) |

## Permissions

- `messages.read`: reads your messages

## What differs from the original

- The delay is a small badge after the author's name, with the delay in words and the original's tooltip, in place of the signal icon before it (a plugin's author-line badge holds words, not a drawing). Its colour follows the original's: gold over the threshold, red at twice the threshold, grey from two minutes. A line under the message is a setting.
- Only messages that arrive while Yapfast is open are timed; history Yapfast loads has no arrival to compare with.
- Not here: the original's Detect Discord Kotlin (old Android clients), which reads the nonce a message was sent with; a plugin isn't given it.
