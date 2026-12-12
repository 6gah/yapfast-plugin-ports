# More Quick Reactions

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

One-click reactions of your own choosing: the first two on a message's hover bar and up to four more as rows in its menu. Reacting again with the same emoji takes yours back. A port of Vencord's MoreQuickReactions.

**Port of** [MoreQuickReactions](https://github.com/Vendicated/Vencord/tree/main/src/plugins/moreQuickReactions) (Vencord, by iamme, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Reactions | string, default 👍 ❤️ 😂 😮 😢 🔥. Emoji separated by spaces. The first two go on the hover bar, the next four in the message's menu. A custom emoji is written name:id. |
| Number of reactions | slider, default 5. The first two go on the hover bar and the rest in the message's menu. |
| Show them on the hover bar | Switch, on by default |
| Show the rest in the message menu | Switch, on by default |

## Permissions

- `messages.send`: can send messages as you
- `servers.read`: reads server details

## What differs from the original

- Vencord widens the quick reactions Discord already shows. Yapfast has no such strip to widen, so this offers reactions of your own choosing instead: two on the hover bar and four in the message's menu, which is what a plugin's slots hold.
- Reacts as you, one click each.
- Number of reactions goes up to six, not Vencord's 42, and Equicord's frequent-emoji source, rows, columns, compact mode and scrolling have no strip to apply to; the emoji are typed, as Yapfast has no emoji picker for a setting.
