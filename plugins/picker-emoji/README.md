# Picker: Emoji

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Keeps the emoji picker and the : suggestions to what you can use: hides emoji your account can't use where you are, can leave other servers' emoji out of the : suggestions, and puts your favourite emoji first there. Each of the three has its own switch. Another plugin that also sets one of these wins that one. A port of BetterDiscord's HideDisabledEmojis and Vencord's NoServerEmojis and FavoriteEmojiFirst (and Equicord's copies). Similar: Whitelisted Emojis.

**Port of** [FavoriteEmojiFirst](https://github.com/Vendicated/Vencord/tree/ff5810de5ac334c912321d7528d6d923d28c2db5/src/plugins/favEmojiFirst) (Vencord, by Aria, Ven, GPL-3.0-or-later); [NoServerEmojis](https://github.com/Vendicated/Vencord/tree/ff5810de5ac334c912321d7528d6d923d28c2db5/src/plugins/noServerEmojis) (Vencord, by UlyssesZhan, GPL-3.0-or-later); [HideDisabledEmojis](https://github.com/zerebos/BetterDiscordAddons/blob/c2fdb36b97e4aee083130381a20ace050dd16621/Plugins/HideDisabledEmojis/HideDisabledEmojis.plugin.js) (BetterDiscord, by Zerebos, see the original); [NoServerEmojis](https://github.com/Equicord/Equicord/tree/main/src/plugins/noServerEmojis) (Equicord, by UlyssesZhan, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Emoji picker | heading |
| Hide emoji you can't use | Switch, on by default. HideDisabledEmojis. Emoji your account can't send where you are (Nitro-only, or from a server you aren't in) leave the picker, and so do servers left with none. (Yapfast's : suggestions already offer only emoji you can use.) |
| The : suggestions | heading |
| Emoji the : suggestions show | Unicode and all servers / Unicode and open server / Only Unicode emoji (default: Only Unicode emoji). NoServerEmojis. Yapfast shows every server's emoji; this keeps Unicode's alone, or Unicode's and the open server's. The picker is not changed. |
| Favourite emoji first | Switch, on by default. FavoriteEmojiFirst. Your favourite emoji come first among the : suggestions Yapfast picked; a favourite outside those is not brought in. |

## Permissions

- `ui.modify`: can change Yapfast's interface

## What differs from the original

- Checked: not built in. Yapfast's settings pages have no emoji option; it only has the plugin hooks for it (ui.picker_options with ui.modify, interface.md:655-670; crates/yapfast-iced/src/plugin_slots.rs filter_emoji and plugin_suggestions). This plugin only says which of them the person wants. When another plugin already set the same field, that plugin wins it; this one then does nothing for that field.
- HideDisabledEmojis: Yapfast's `:` suggestions already offer only emoji your account can use, so hide_unavailable changes only the picker: emoji you can't use leave it, and a server left with none leaves the picker, as the original also hides empty categories. The original's 'other nitro promo' hiding is not done: Yapfast's picker has no Nitro promo.
- NoServerEmojis: the choice (Unicode only, or Unicode and the open server's, or all) changes the : suggestions only, as in the original. 'The open server' is the server you have open; in a DM it leaves server emoji out. The default is Unicode only, as in the original (Yapfast's own way, all servers, is the "all" choice, which leaves the field alone); the choices keep the original's values so imports carry over.
- FavoriteEmojiFirst: favourites come first among the : suggestions Yapfast has already picked (Yapfast's own favourites list). This is NOT the same as the original: Yapfast cuts the suggestions to its first few matches and only then moves favourites up, so a favourite outside that cut is not brought in, while the original sorts all matches before cutting. needs-host-API: ui.picker_options favourites_first sorting before the suggestion cut (ui.set_suggestions only adds the plugin's own items after Yapfast's emoji, ten at most, so the plugin cannot supply or reorder the emoji list).
- Added: each of the three behaviours is its own switch or select, and each can go back to Yapfast's own way. A choice that is Yapfast's own way is not claimed, so it leaves the field to other plugins. Not added: hiding chosen servers (hide_servers) belongs to the whitelisted-emojis port.

## Notes

- Equicord's NoServerEmojis is the same code as Vencord's. Equicord's favEmojiFirst folder is a different, much larger plugin (emoji aliases and favourites management), so it is not ported here; only Vencord's FavoriteEmojiFirst behaviour is.
