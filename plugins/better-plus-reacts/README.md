# Better Plus Reacts

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Type +:emoji: to react to the last message, ++:emoji: to the one before it, and so on, instead of sending a message. A port of Equicord's BetterPlusReacts.

**Port of** [BetterPlusReacts](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/betterPlusReacts) (Equicord, by Joona, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Most pluses counted | integer, default 10 |
| Count your own messages too | Switch, on by default |
| Say what was reacted to | Switch, on by default |

## Permissions

- `messages.intercept`: can change what you send
- `messages.read`: reads your messages
- `messages.send`: can send messages as you
- `messages.send.background`: sends messages automatically, without you doing anything. Automated sending can get your Discord account banned.
- `servers.read`: reads server details

## What differs from the original

- Messages are counted from the ones this plugin has seen in the open conversation (it reads the recent history when you open one), not from Discord’s own cache.
- The message you typed is stopped with a short note saying what was reacted to; there is a switch to leave the note out.
- The +:emoji: you typed stays in the message box after the reaction, for you to clear or change: Yapfast lets a plugin write the box only right after you used that plugin, and sending a message isn't that.

## Notes

- Needs the plugin to be allowed to stop a send: that is how +:emoji: is kept from being posted as text.
- The reaction is made while your message is being sent, which Yapfast doesn't count as you asking this plugin for something, so it needs the permission to act without a keystroke. It only ever reacts when you send a +:emoji: message.
