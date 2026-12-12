# Show Me Your Name

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Shows any mix of a person's custom nickname, friend nickname, server nickname, display name and username as one name: pick a format or write a template such as {custom, friend, nick} [{display}] (@{user}). Choose where it shows, leave people out, and give anyone a custom nickname from their menu. A port of ShowMeYourName from Vencord, Equicord and BetterDiscord.

**Port of** [ShowMeYourName](https://github.com/Vendicated/Vencord/tree/main/src/plugins/showMeYourName) (Vencord, by Rini, TheKodeToad, rae, GPL-3.0-or-later); [ShowMeYourName](https://github.com/Equicord/Equicord/tree/main/src/plugins/showMeYourName) (Equicord, by Etorix, Rini, TheKodeToad, sadan, prism, penguinwokrs, GPL-3.0-or-later); [ShowMeYourName](https://betterdiscord.app/plugin/ShowMeYourName) (BetterDiscord, by KingGamingYT, see the original). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Name format | Nickname [name] (@user) / Username (nickname) / Nickname (username) / Nickname (@username) / Username only / Nickname only / My own template (default: Nickname [name] (@user)). What a name is made of. The first name that exists is shown as it is; the others follow in the order given, with their brackets. |
| Template | string, default {custom, friend, nick} [{display}] (@{user}). Up to four parts, each one name or several to fall back on, in braces: {custom}, {friend}, {nick}, {display}, {user}. Put up to three symbols before or after a part, as [{display}] or (@{user}). Example: {custom, friend, nick} [{display}] (@{user}). |
| Between the names | A space / Nothing / A dot / A dash / A bar / A slash / A comma / My own (default: A space) |
| My own separator | string. Put between the names, as typed. |
| Leave out repeated names | Switch, on by default. If two of the names are the same, show it once. |
| Tell nicknames from display names | Switch, off by default. Yapfast gives one name per person: the server nickname if they have one, else the display name. On, each profile is fetched once to tell the two apart: one Discord request per person and server. |
| In messages | Switch, on by default. On the author line of each message. |
| In mentions | Switch, on by default |
| In the member list | Switch, on by default |
| In the voice list | Switch, on by default |
| In who is typing | Switch, on by default |
| On profiles | Switch, on by default. The card and the full profile. Yapfast's handle line under the name already shows the username. |
| My own name too | Switch, on by default |
| Friend nicknames only in DMs | Switch, off by default. In servers, a friend's nickname for someone isn't used. |
| Custom nicknames only in DMs | Switch, off by default. In servers, the nicknames you set here aren't used. |
| Leave these people as they are | person. Their names stay as Yapfast shows them. |
| Hide names | Off / Usernames / Every name (default: Off). Yapfast can't tell a plugin that streamer mode is on, so this is a switch of its own: it cuts the names it covers to their first letter. |

## Permissions

- `people.read`: reads people's profiles
- `storage`: keeps its own data

## What differs from the original

- One name, drawn the way Yapfast draws any name. The originals draw the first name in the person's role colour and the others after it in the muted ink, each name in its own colour (Equicord's five name colour settings, with Role, Role+15 and the like), font and Nitro display name effect, glowing or animated. A plugin's answer is one plain line in one colour, so the names follow each other in Yapfast's own name ink, the brackets and the @ still in place: the colour settings, Ignore fonts, Ignore effects, Animate effects, Always animate effects and Gradient glow aren't here (needs-host-API: identity.display_name_parts, a name made of runs that each take a tone or colour).
- Equicord shows the whole format in messages, replies and mentions and only the first name in the typing strip, the member list, voice, profiles and reactions. Yapfast takes one name per person and server, so every place you switch on shows the whole format (needs-host-API: identity.names_per_place, a different name in each place).
- Where it shows are Yapfast's six places: messages (Yapfast says nothing about a reply preview, so it has no switch), mentions, the member list, the voice list, who is typing and profiles. Equicord's separate Replies, Reactions, Search and mention autocomplete, Active Now, DM list and Friends list aren't places Yapfast tells a plugin about (needs-host-API: identity places for reply, reaction, autocomplete, DM list and friends list). Vencord's Also apply to reply previews and Equicord's Hide the default @ aren't offered for the same reason (needs-host-API: identity.mention_prefix).
- Yapfast gives the plugin one name per person (the server nickname if they have one, else the display name), not the three Discord keeps apart, and the username only for the member list and profiles. Without Tell nicknames from display names, {nick} is that name in a server and {display} is that name everywhere, so the default format shows the name once; switched on, each profile is fetched once (one Discord request per person and server) to tell a server nickname from a display name, which is untested against live Discord. The username of an author outside the open member list is found with one in-app lookup per person (needs-host-API: identity request carrying nick, global name, username and friend nickname).
- {friend} is the nickname you gave a friend. Yapfast gives the plugin it only for a friend who isn't in the open conversation's member list, so in a DM and in most servers it is empty and the next name in the template takes over (needs-host-API: people.get and people.member carrying the friend nickname beside the username).
- Streamer mode can't be read by a plugin (needs-host-API: streamer mode state), so Equicord's and Vencord's cut-to-first-letter is a switch of its own, Hide names (Off, Usernames, Every name) in place of following the mode.
- Bots' discriminators (Equicord's Append discriminators) and Vencord's Use display names in place of usernames aren't offered: Yapfast sends no discriminator, and a format with {display} instead of {user} does the second.
- Equicord's Include names text box is a Name format list of ready-made formats (Equicord's default; Vencord's four modes; BetterDiscord's name and @username) and My own template, which takes Equicord's template as it is, checked the same way, with a preview of the result on the page. Its Name separator is a list of separators with My own.
- Equicord's SMYN Nickname window and its menu row are a Set SMYN Nickname row on a person's menu with the same window (a field, Reset and Save), and a Custom nicknames list on the page with everyone given one (Edit, Remove). Yapfast's menus have no row that changes its words, so it says Set rather than Add or Change.
- A name is cut to 64 characters, the most Yapfast takes.
- Added: leave chosen people as they are, your own name on or off, and Friend and Custom nicknames only in DMs on their own. Which servers and DMs it works in is Yapfast's own Where it runs on the plugin's page.

## Notes

- Yapfast asks once per person and server and keeps the answer for five minutes: a changed setting asks everyone again at once.
- It reads the member list at most once per 25 questions and asks about one person once, and only when an author's username isn't known; these stay inside the app. Tell nicknames from display names is the only setting that asks Discord.
