# Custom Timestamps

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Show each message's time in a pattern of your own, different for today, yesterday, this week and older days. A port of Equicord's CustomTimestamps and BetterDiscord's CompleteTimestamps; the 12/24-hour clock, seconds and date order are already in Settings > Messages.

**Port of** [CustomTimestamps](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/equicordplugins/customTimestamps) (Equicord, by Rini, nvhhr, Suffocate, Obsidian, GPL-3.0-or-later); [CompleteTimestamps](https://github.com/mwittrien/BetterDiscordAddons/blob/3c99898d89d6516a03f66023d896262e2f438ea1/Plugins/CompleteTimestamps/CompleteTimestamps.plugin.js) (BetterDiscord, by DevilBro, see the original); [DontRoundMyTimestamps](https://github.com/Vendicated/Vencord/tree/main/src/plugins/dontRoundMyTimestamps) (Vencord, by Lexi, GPL-3.0-or-later); [ReplyTimestamp](https://github.com/Vendicated/Vencord/tree/main/src/plugins/replyTimestamp) (Vencord, by Kyuuhachi, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Start from | Yapfast's own times / Equicord's default / Today at 2:30 PM / Today at 14:30 / 2026-11-29 14:30 on every day / Short, by age (default: Yapfast's own times). A ready-made set of patterns. The patterns below, when filled in, win over it. |
| One pattern for every day | string. Used for any day below that is left empty. Words go in [brackets]. Tokens: YYYY YY MMMM MMM MM M Do DD D dddd ddd HH H hh h mm m ss s A a (moment.js). |
| Today | string. Messages sent today, for example [Today at] h:mm A |
| Yesterday | string. For example [Yesterday at] h:mm A |
| The six days before | string. For example dddd [at] HH:mm |
| Older days | string. For example YYYY-MM-DD HH:mm:ss |

## Permissions

- `ui.modify`: can change Yapfast's interface

## What differs from the original

- Already in Yapfast, so not repeated: the 12/24-hour clock, seconds and the date order are Settings > Messages (crates/yapfast-iced/src/settings/pages/messages.rs). This plugin adds free patterns, and a pattern per day.
- Patterns are moment.js tokens as in the originals, but Yapfast keeps four of them by the message's day (today, yesterday, the six days before, older) instead of the original's cozy, compact, tooltip and aria-label patterns. The original's [calendar] word is these four patterns; the 'Start from' choices stand in for its defaults ("Equicord's own" is its default set). LT, LLLL and the other moment macros are not tokens: write them out (h:mm A, dddd, MMMM Do YYYY).
- Only a message's time on its author line takes the patterns; each pattern is one line of at most 64 characters (Yapfast's limit).
- needs-host-API: ui.time_options tooltip pattern (the hover time of a message, the original's Tooltip and Edited Time Tooltips settings are left out).
- needs-host-API: ui.time_options for the reply line's time (ReplyTimestamp's time on the replied-to message) and for Discord's <t:...> stamps and their tooltips (the original's Markup/Embed/Audit logs places).
- needs-host-API: relative time rounding (DontRoundMyTimestamps rounds 'in 7.6 years' down; Yapfast's relative stamps and <t:...:R> are not reachable, and [relative]/[calendar] live words are not tokens).
- The plugin's page has the pattern fields with a preview of the four days under them: a copy of what each pattern gives now, worked out in the plugin with its own moment.js formatter, in place of the original's demo message.
