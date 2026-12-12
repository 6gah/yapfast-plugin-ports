# Mod View

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Mod View: Discord's moderator panel on a member, beside the channel (Open in Mod View on a member's menu in a server you moderate). Message (their profile), Kick, Ban, Time out, one-click timeouts, Remove timeout, roles you may give or take, timeout time left, new-account flag, message, link and media counts, moderation permissions (with Server Owner), every permission with the roles that give it and what this channel's overwrites change. WARNING: Kick, Ban, Time out, quick timeouts and role changes ACT on the server as you, at once or after the same confirmation Yapfast's own member menu asks; a one-click timeout asks nothing. Discord's own permissions decide what works. A port of Yapfast's Mod View.

**Port of** [Mod View (open mod view on a server member)](https://github.com/yapfast/yapfast/pull/345) (Yapfast (after Discord's Mod View), by 6gah, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Open in Mod View on a member's menu | Switch, on by default. A row in a member's right-click menu in a server channel, under Yapfast's own rows. |
| Only where you can moderate | Switch, on by default. Show the row only where your account has Administrator, Manage Server, Kick, Ban, Time Out Members, Manage Roles or Manage Nicknames, as Discord does. Off: every server shows it, and the panel holds only what Discord lets you read. |
| Moderation buttons | Switch, on by default. Kick, Ban, Timeout, Remove timeout and a role's x or Add act on the member as you, in the server's audit log. Kick, Ban and Timeout ask first. Off: the panel only reads. Discord's own permissions decide what works. |
| One-click timeouts | Switch, on by default. 60s, 5m, 10m, 1h, 1d and 1w under Timeout: ONE CLICK times them out, with no question. A Yapfast addition to Discord's Mod View. |
| Add and remove roles | Switch, on by default. An x on the roles you may take away and Add rows for the roles you may give, each acting at once. |
| Signals | Switch, on by default. Flags worth a look at the top of the panel. |
| Flag an account made less than this many days ago | integer, default 7. A Yapfast addition to Discord's Mod View. 0 turns the flag off. |
| Timeout | Switch, on by default. Whether they are timed out, and how long is left. |
| Count the timeout down each second | Switch, on by default. Draws the open panel again every second while the member is timed out, as Discord counts it. Off: the time is read when the panel opens or is refreshed. |
| Server activity | Switch, on by default. Counts of their messages, links, pictures and videos from Discord's search: one search on open or Refresh, three more when you press Count (Links, Media). Discord limits searches; channels you can't read aren't counted. |
| Mod permissions | Switch, on by default. The moderation permissions they hold, the ones Discord asks moderators to protect with two-factor authentication in red. |
| All granted permissions | Switch, on by default. A second page listing every permission they hold, with its group, what it allows and the roles that give it. |
| This channel's overwrites | Switch, on by default. On All Granted Permissions: what the open channel's permission overwrites allow or deny them there. One local read when the page opens. |
| Roles | Switch, on by default. Their roles, highest first, each with its colour. |
| Account | Switch, on by default. When they made their Discord account and when they joined this server. |
| Dates written as | 30 July 2025 / July 30, 2025 / 30 Jul 2025 / 2025-07-30 (default: 30 July 2025) |

## Permissions

- `people.read`: reads people's profiles
- `servers.read`: reads server details
- `servers.manage`: can change servers you manage
- `messages.search`: searches your messages through Discord's search, as the search box does
- `clipboard.write`: copy text to your clipboard when you click something in it
- `storage`: keeps its own data

## What differs from the original

- Name: the plugin's id and slug stay `mod-view-lite` so installs keep working; its display name is now `Mod View`, since it is no longer a read-only lite version.
- Checked: Yapfast has no Mod View of its own on main (searched crates/yapfast-iced/src, crates/yapfast-core/src, docs). Its member menu already has Time out, Kick, Ban and Roles; this panel is the pull request's: those actions, signals, activity, permissions, roles and account in one place.
- Where it opens: the pull request draws the panel beside the channel in place of the member list. Here it is the host's `aside` slot, beside the channel on the theme's aside ground, with Close; the first row is the title. It stays while you change channels in the same server and closes for another server.
- The row: the pull request shows Open in Mod View first among the moderation rows, for anyone holding Administrator, Manage Server, Kick, Ban, Time Out Members, Manage Roles or Manage Nicknames. A manifest row's `when.permission` names ONE permission, so seven rows would show several times to an administrator. The row is drawn from the menu.user slot from the account's permissions in the open server (any of the seven, as Discord checks) and sits after Yapfast's own rows under the plugins' line. needs-host-API: `when.permission` taking a list (any of), and a row position before Yapfast's moderation rows.
- Actions (DESTRUCTIVE, WARNING): Kick, Ban and Time out open a confirmation in Yapfast's own words (title, text, reason box, Ban's `DELETE THEIR MESSAGES FROM` choices, Time out's `DURATION` choices), then call `discord.moderate`. Remove timeout, the quick timeouts (60s, 5m, 10m, 1h, 1d, 1w: ONE click, no question, a Yapfast addition of the pull request) and a role's x or Add act at once, as the pull request does. They are the account's own actions in the server's audit log; Discord's own permissions decide and a refusal is shown as Discord's sentence. A setting turns each group off.
- Who may do what: the buttons show only when the account's permissions in the server allow it, it outranks the member (the owner outranks everyone and cannot be moderated), they are not the account, and for a timeout they are not an administrator. When the account's own roles can't be read the buttons still show and Discord decides. The Add rows list at most 60 roles (a side panel holds 256 elements).
- Message button: the pull request opens a DM. The panel has a Profile button instead (the profile has Message). needs-host-API: `discord.open_dm {person}`.
- Signals: Unusual DM Activity, and Account's Join Method and Invited by rows, need Discord's members search entry. needs-host-API: `servers.member_lookup {server, person}` answering `joined_at`, `join_source_type` and invite code, `inviter_id`, `unusual_dm_activity_until`. The new-account flag (a Yapfast addition in the pull request, days a setting) is here. The Signals heading is left out when nothing is flagged, where the pull request draws it empty, so it never says a signal is absent that could not be read.
- Moderator Action Log (what moderators did to them, with its own page and Load More) is missing. needs-host-API: `servers.audit_log {server, target?, before?}` (View Audit Log permission).
- Server activity: the pull request asks one `messages/search/tabs` request. Plugins run messages.search: Messages is one search when the panel opens and on Refresh; Links and Media show a Count button that asks the other three (has:link, has:image, has:video) one at a time. Media is pictures plus videos (a message with both counts twice). A count can say Indexing. The counts do not open Yapfast's search as the pull request's do. needs-host-API: `ui.open_search {query}`.
- Permissions: worked out from the server's roles (servers.details) and the roles they hold. The server's owner (servers.details `owner`) is marked with a crown and Server Owner and holds every permission, as in the pull request. Added: All Granted Permissions starts with what the open channel's permission overwrites (rooms.overwrites) allow or deny them there, worked out in Discord's order (@everyone, their roles, then their own overwrite); the pull request does not count overwrites. A timeout doesn't take permissions away, as in the pull request.
- Timeout time left counts down every second by waking the plugin once a second and drawing the panel again while it is open on a timed-out member (Count the timeout down each second is on). Nothing runs otherwise. needs-host-API: a self-updating text cell (`text` with `countdown_to`).
- Look: permission and role chips are Yapfast's own icon-and-words and colour-dot cells; a role's dot is the role's own colour (a literal, from Discord). The pull request's chips have a faint ground (needs-host-API: a `tint` face on a widget `badge` cell, which exists only on author badges) and its icons Discord's logo, a warning triangle and a user-plus (needs-host-API: icons `alert-triangle`, `discord`, `user-plus` in ui::ICONS; the lines use calendar, user, users and crown). None of the three icons has landed.
- Added: settings for Moderation buttons, One-click timeouts, Add and remove roles, This channel's overwrites, each section, Where it shows (a server picker), dates written four ways, the number of days that make an account new. Kept from the pull request's additions: quick timeouts, Copy mention, the new-account flag.

## Notes

- WARNING: this plugin can kick, ban, time out and change roles of server members as you. Kick, Ban and Time out ask first; the one-click timeouts, Remove timeout and role changes do not. Turn Moderation buttons off to make the panel read-only. It reads a member's profile from Discord and, with Server activity on, searches the server's messages once each time the panel opens (three more when you press Count).
