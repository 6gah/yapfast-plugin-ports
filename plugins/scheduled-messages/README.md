# Scheduled Messages

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Schedule a message with /schedule: after a delay (10m, 1h30m) or at a time, in the conversation you typed it in. Yapfast must be running when it is due. It sends as you without you being at the keyboard, which Discord can treat as automation: read the README before using it. A port of Equicord's ScheduledMessages.

**Port of** [ScheduledMessages](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/scheduledMessages) (Equicord, by mmeta, prism, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Show the calendar button beside the message box | Switch, on by default. Opens a small form to schedule the message with. |
| Most per conversation in the same minute | slider, default 3. Max scheduled messages per channel that can fire in the same minute. The rest wait for the next minute. |
| Show toast notifications when messages are sent | Switch, on by default |
| Send late messages up to, in minutes | integer, default 10. If Yapfast was closed when a message was due, it is still sent up to this many minutes late. Later than that, it is dropped, and you are told. |

## Commands

- `/schedule when text`: Send a message later
- `/scheduled`: List the messages waiting to be sent
- `/unschedule number`: Cancel a scheduled message

## Permissions

- `messages.send`: can send messages as you
- `messages.send.background`: sends messages automatically, without you doing anything. Automated sending can get your Discord account banned.
- `storage`: keeps its own data

## What differs from the original

- Scheduling is the calendar button beside the message box (the original's Schedule Message form: Delay in minutes or Specific Time, with its error line) or a /schedule command, with a delay, a time, or a date and time. /scheduled opens the Scheduled Messages list (each message with a red Remove, Clear All, Close, and the empty state); /unschedule is still the typed way to cancel one. The button is the original's calendar, but it opens the form at once instead of turning a schedule mode on for the next message you send, so it has no green state. A card, and the form's "Scheduling for" line, name the kind of conversation (a channel or a direct message), not its name: a plugin can't read a channel's name without reading servers.
- Times are on the computer's clock, as the original's date field is (the application's time zone, app.locale). A message is scheduled at one fixed moment, so a later change of time zone does not move it.
- Yapfast must be running when a message is due. One that came due while it was closed is sent on the next start if it is no later than the grace setting, and dropped otherwise.
- A message Discord or Yapfast refuses (a rate limit, a lost connection) is tried again 30 seconds later, up to three times, and you are told; nothing is capped on how many wait.
- Equicord's check interval doesn't apply: each message is sent on a timer at its time, not found by checking every few seconds. Its phantom messages (what's waiting, shown in the chat) aren't drawn: a plugin can't put a local-only message in a conversation.

## Notes

- RISK: this sends messages as you while you are not at the keyboard. Discord's rules treat automated sending of that kind as a reason to act against an account, and the plugin asks for messages.send.background because of it. Yapfast keeps its own limit of five sends in ten seconds. Use it at your own discretion.
