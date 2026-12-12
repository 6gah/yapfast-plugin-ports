# Message Notifier

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Get toasts for when chosen users send a message, anywhere Yapfast sees it except the channel on screen; click one to jump there. Choose people by ID or from their menu. A port of Equicord's MessageNotifier. Similar: Keyword Notify, Hop On, Toast Notifications. This one goes by who wrote; Keyword Notify goes by words and Hop On by a pattern that opens a link.

**Port of** [MessageNotifier](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/messageNotifier) (Equicord, by cassie, mochienya, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Also send a system notification | Switch, off by default |
| Users | string. Kept for older versions: moved once into the Users list on the plugin's page. |

## Permissions

- `messages.read`: reads your messages
- `servers.read`: reads server details
- `notifications`: shows notifications
- `storage`: keeps its own data
- `people.read`: reads people's profiles

## What differs from the original

- The toast is Yapfast's, bottom right, drawn as Yapfast's own list row rather than Vencord's card: the sender's round avatar, “<Name> sent a message” in sentence case and “Click to jump to <place>” under it (the original's 4rem rounded picture and capitals are not drawn); Yapfast's frame has Dismiss in place of the X and progress bar. A click opens the message.
- Users are picked by name with their avatars (from your friends, the open conversation's members and the people who write while it runs) or added from a person's menu, not typed as ids; ids typed before are moved into the list once. Added: a system notification as well.
