# Ping Notifications

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

The original's card in Yapfast for DMs and mentions while you're in the app (the author's avatar, who wrote where, and the message), with mentions, channels, roles and emoji as readable words. Yapfast already sends a desktop notification for DMs and mentions while you're away, so this draws no system notification. A port of Equicord's PingNotifications. Similar: Toast Notifications.

**Port of** [PingNotifications](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/pingNotifications) (Equicord, by smuki, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Friends | Switch, off by default. Notify when friends send messages in servers |
| Mentions | Switch, on by default. Notify when someone @mentions you directly |
| Dms | Switch, on by default. Notify for direct messages (DMs) |
| Also while Yapfast isn't in front | Switch, off by default. Yapfast's own desktop notification already covers DMs and mentions then; on, the card shows as well |
| Show In Active | Switch, off by default. Show notifications even for currently active channel |
| Ignore Muted | Switch, on by default. Skip notifications from muted servers, channels, or users |
| Characters of the message shown | integer, default 200 |

## Permissions

- `messages.read`: reads your messages
- `servers.read`: reads server details
- `people.read`: reads people's profiles

## What differs from the original

- Yapfast already sends a desktop notification for DMs and mentions, with the author and the message's words, while Yapfast isn't in front (Settings > Notifications, crates/yapfast-iced/src/settings/pages/notifications.rs; a click opens the conversation, 'Show what messages say' turns the words off), so this port draws no system notification and shows its card only while you're in Yapfast. It adds only what Yapfast lacks: the in-app card (the original's look), the friends-in-servers option and the per-card rules below. 'Also while Yapfast isn't in front' shows the card then too.
- Not carried over: Do Not Disturb (Yapfast gives plugins no read of your own status) and muted people for Ignore Muted (only muted servers and channels are known, as Yapfast said when the plugin started or a conversation was opened). Yapfast’s own notification settings still apply to its own notifications, not to the card.
- The card is Yapfast's toast, bottom right, drawn as Yapfast's own list row rather than Vencord's card: the author's round avatar (its initial while it loads), “Ada in general” in sentence case, and the message under it (in Yapfast's quieter line colour); Yapfast's toast frame has its own Dismiss in place of the X and progress bar, and the original's 4rem rounded picture and capitals are not drawn. A click opens the message, as the original's.
- Mentions in the text are read from the names Yapfast already knows; someone it can’t name shows as @someone.
- Added: how many characters of the message are shown (the original shows 200).

## Notes

- Yapfast's own desktop notification (Settings > Notifications) covers you while Yapfast is out of front; this card is for while you're in it.
