# Permissions Viewer

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

See what a member, a channel or a server's roles may do, even where you can't edit them. View permissions on a member's, a channel's, a server's or a role's menu opens a window with every permission a role grants or a channel overwrite allows or denies, who gives each one, and a search; a member's profile can list their permissions too. A port of Vencord's PermissionsViewer and BetterDiscord's PermissionsViewer.

**Port of** [PermissionsViewer](https://github.com/Vendicated/Vencord/tree/ff5810de5ac334c912321d7528d6d923d28c2db5/src/plugins/permissionsViewer) (Vencord, by Nuckyz, Ven, GPL-3.0-or-later); [PermissionsViewer](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/plugins/permissionsViewer) (Equicord, by Nuckyz, Ven, GPL-3.0-or-later); [PermissionsViewer](https://github.com/zerebos/BetterDiscordAddons/blob/49cdbe56ffc5d9d815663d83454cbe361af2b2cf/Plugins/PermissionsViewer/PermissionsViewer.plugin.js) (BetterDiscord, by Zerebos, see the original). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Menu rows | Switch, on by default. View permissions on a member's, a channel's, a server's and a role's menu. |
| Permissions on profiles | Switch, on by default. A Permissions section on a member's profile in a server, listing what their roles let them do. It reads the server's roles when a profile opens, and trusts them for a minute. |
| Which profiles | Card and full profile / Full profile only (default: Card and full profile). The small card, or only the full profile. |
| Which permissions on a profile | Every permission they hold / Only the powerful ones (default: Every permission they hold). Every permission their roles give, or only the powerful ones Discord asks moderators to protect with two-factor authentication. |
| Which role gets the credit | Highest role / Lowest role (default: Highest role). The sort method used for defining which role grants a member a certain permission: the highest role that has it, or the lowest. |
| Show neutral permissions | Switch, off by default. Also list the permissions a role or an overwrite neither allows nor denies, in the muted ink. |
| A member's permissions in the open channel | Switch, on by default. On a member's window: one more view of what they may do in the channel you have open, once its overwrites are worked in, in Discord's order. One extra read when the window opens. |

## Permissions

- `people.read`: reads people's profiles
- `servers.read`: reads server details
- `clipboard.write`: copy text to your clipboard when you click something in it
- `storage`: keeps its own data

## What differs from the original

- Checked: not built in for everyone. Yapfast's own Roles page (server_settings/roles/editor.rs) and a channel's Permissions page (channel_settings.rs) show and edit permissions, but only to people who hold Manage Roles (application/server_settings/mod.rs: the Roles page; application/channel_settings/mod.rs `channel_sections`); a profile lists a member's role chips and no permissions. This port is the read-only view for anyone. Mod View (the mod-view-lite port) already shows one member's moderation permissions and every granted permission with its roles, to moderators, in a side panel; this one is for any member, channel, server or role, in one window, and adds the channel and server views.
- Where it opens: a View permissions row on a member's menu (a server channel must be open, as the original needs a server), a channel's menu, a server's menu and its header's menu, and a role's menu on a profile. The original's modal and BetterDiscord's Svelte window are one Yapfast dialog: a title, a drop-down of what to look at (with the role's icon or the member's picture), a search over the drop-down, the picked one's permissions in Discord's own groups with a tick for allowed and a cross for denied, a search over the permissions and a Show neutral permissions switch (BetterDiscord's setting, kept).
- The window's list is a drop-down with a search box, not the original's sidebar of Special Views / Server Roles / Users, because a dialog is one column of rows; a drop-down holds 64 options, so a server with more roles asks you to search to narrow the list. Roles are listed highest first, @everyone last; a member's window starts with Effective permissions, then In #channel, the owner's view, then their roles; a channel's with You here, role overwrites then member overwrites; a server's with You, then each role. Added: a Combined view for a member and the account's own permissions (servers.details and rooms.overwrites give them).
- Granted by: a member's permissions show the first role in the sort order (Vencord's Highest or Lowest role setting) at the row's end, with every role that gives it in the hover; Administrator in a role counts as giving everything and the owner is Server owner. The sort setting is a select with the same two choices.
- A member's profile gets a Permissions section (Vencord's button in the roles list and BetterDiscord's popout list in one): each permission their roles give as a chip with the role's own colour (a literal from Discord) and Granted by in its hover, the powerful ones only if you choose, and a Details button opening the window. Yapfast's profile has no Permissions button in its roles list to add to, so this is a plugin section after the roles; it can be limited to the full profile, and to servers chosen from a list. needs-host-API: a button slot in the profile's roles section (the original puts its button there).
- Who is a member: people.member answers for the conversation on screen only, and only for people in the member list Yapfast has (Discord sends it a page at a time). For someone it lacks, their profile's role names (people.profile) are matched to the server's roles by name; when two roles share a name the window says so ("Roles matched by name; two roles share a name.") because both are credited; if neither answers, the window says their roles couldn't be read. A server other than the open one can't be asked about a member. A role's members are not listed anywhere, so the original's role to users view is not possible. needs-host-API: `people.member` for a server that isn't open, and a role's member list.
- A channel's overwrites: rooms.overwrites gives the ones Discord sent the account, so a channel the account can't see has none to show. Members with an overwrite are named from what Yapfast already knows of them (people.get); one it doesn't know shows as Unknown member. The original asks Discord for them (GUILD_MEMBERS_REQUEST). A channel with nothing overwritten (or only an empty @everyone) says so in a toast and opens nothing, as BetterDiscord's does. Thread and group DM menus have no row: they inherit their parent's overwrites.
- Added: a member's permissions in the open channel worked out in Discord's order (@everyone, their roles, their own overwrite; the same arithmetic as Mod View), a setting; Copy ID for a role or member (Vencord's list menu; its View as role needs a Discord client and is left out); permissions on profiles by server (a scope picker) and which profiles; a search over both lists; neutral permissions on request. The role list the window reads is kept for a minute; nothing runs on a timer.
- Look: tick and cross are Yapfast's check and close icons in the success and danger tones; the permission's words are in the normal ink with Discord's description in the hover; no colours or sizes of the plugin's own except a role's colour, which is Discord's. needs-host-API: a minus or dash icon for neutral rows (none in ui::ICONS: neutral rows are the muted words without a mark), and a tint face on a swatch cell so profile chips can look like Discord's pills.

## Notes

- Reads only: it never changes a role, a channel or a member. It reads a server's roles (servers.details), the open server's member list (people.member), a member's profile (people.profile) when the list lacks them, a channel's overwrites (rooms.overwrites) and, with the channel setting on, the open channel's once per window.
