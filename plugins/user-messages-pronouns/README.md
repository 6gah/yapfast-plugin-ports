# User Messages Pronouns

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Shows people's pronouns beside their names in chat, from their Discord profile (their server profile first) or from PronounDB, whichever you prefer, lowercase or capitalised. Yapfast already shows Discord's pronouns on profile cards, so the plugin adds PronounDB's there. A port of Vencord's UserMessagesPronouns and its earlier PronounDB.

**Port of** [UserMessagesPronouns](https://github.com/Vendicated/Vencord/tree/main/src/plugins/userMessagesPronouns) (Vencord, by Tyman, TheKodeToad, Ven, Elvyra, GPL-3.0-or-later); [PronounDB](https://github.com/Vendicated/Vencord/tree/409f47bf2441b24ceac8fc0f2388490e1b10d69d/src/plugins/pronoundb) (Vencord, by Tyman, TheKodeToad, Ven, Elvyra, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Pronouns format | Lowercase / Capitalized / As the person wrote them (default: Lowercase). The format for pronouns to appear in chat |
| Pronoun source | Discord / PronounDB, then Discord / Discord, then PronounDB / PronounDB (default: Discord). PronounDB (pronoundb.org) lets people set pronouns once for many apps; using it sends it the IDs of the people on screen. Discord's pronouns are read from each author's profile, one every 1.5 s; heavy use can hit Discord's limits. |
| Badge style | Quiet, as the time is / Plain / Accent (default: Quiet, as the time is) |
| Show self | Switch, on by default. Enable or disable showing pronouns for yourself |
| Show in messages | Switch, on by default. Show pronouns beside names in chat |
| PronounDB on profile cards | Switch, on by default. Yapfast already shows Discord's own pronouns on profile cards; this puts PronounDB's there too. |

## Permissions

- `people.read`: reads people's profiles
- `messages.read`: reads your messages
- `network`: connects to the sites it lists, and can have Discord open links to them as you
- hosts: `pronoundb.org`

## What differs from the original

- Yapfast already shows Discord's pronouns on the profile card and the full profile (after the handle), so this port doesn't draw those. It adds only what Yapfast lacks: pronouns beside names in chat, and PronounDB as a source, whose pronouns it also puts on the profile card (PronounDB on profile cards, off for chat-only).
- Discord's pronouns are read from each author's profile through Yapfast (which keeps them), one at a time, 1.5 seconds apart and at most 60 new reads in 10 minutes (heavy use can still meet Discord's limits), where the original used only profiles Discord had already sent; so they show for people whose card you never opened, after a moment.
- The pronouns are a badge after the name, up to 24 characters (the rest is in its tooltip), not text beside the time. Compact mode is Yapfast's own layout.
- PronounDB, which Vencord's plugin dropped, is back as a choice of source (off unless you pick it): it sends the user IDs on your screen to pronoundb.org, 50 a request.
- Bots are left out once Yapfast says they are bots; system and AutoMod messages have no author badge in Yapfast anyway.
- Pronoun source starts at Discord, as Vencord's current plugin reads only Discord's, where the old PronounDB plugin preferred PronounDB. Added: Discord only and PronounDB only as sources, as-written case, a badge style. The settings are grouped under Pronouns and Where they show.
