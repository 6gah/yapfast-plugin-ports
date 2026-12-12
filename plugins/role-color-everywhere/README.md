# Role Color Everywhere

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Gives people's names their role colour where Yapfast doesn't: in mentions, the voice list, the typing strip and on the profile card. Yapfast already colours the author line and the member list, so the plugin adds only the lightening there. A port of Vencord's RoleColorEverywhere and BetterDiscord's MoreRoleColors.

**Port of** [RoleColorEverywhere](https://github.com/Vendicated/Vencord/tree/main/src/plugins/roleColorEverywhere) (Vencord, by KingFish, lewisakura, AutumnVN, Kyuuhachi, jamesbt365, GPL-3.0-or-later); [MoreRoleColors](https://betterdiscord.app/plugin/MoreRoleColors) (BetterDiscord, by Zerebos, see the original). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Your own name too | Switch, on by default |
| Colour names in | heading. Yapfast already colours the author line and the member list itself. |
| Mentions | Switch, on by default. A person mentioned in a message. |
| Voice list | Switch, on by default. The people in a call. |
| Typing strip | Switch, on by default. Who is typing above the composer. |
| Profile | Switch, on by default. The profile card and the full profile. |
| Lighten dark colours (%) | slider, default 0. Mixes a role colour toward white so a dark one stays readable. Above 0 it also takes over the author line and member list (when any place is on), which Yapfast colours itself. |

## Permissions

- `people.read`: reads people's profiles

## What differs from the original

- Yapfast already colours the author line and the member list with the person's role colour (message/mod.rs, members.rs), so this port doesn't draw those; it adds the role colour only where Yapfast has none: a person's mention, the voice list, the typing strip and the profile card. It answers each person's colour as how they look, with each place named, so Yapfast's own colour is never covered over (an answer there would also replace a name style the person wears).
- Added: a switch for each place (mentions, voice list, typing strip, profile), as Vencord's chatMentions and voiceUsers; with all four off nothing is coloured, even when lightening.
- Added: lighten dark colours. It changes the colour Yapfast draws, so at anything above 0 the answer covers the author line and the member list as well.
- The original's colours on role mentions, on the member list's role headers and on the message text itself have no hook in Yapfast, so they stay as they are.
