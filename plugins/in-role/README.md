# In Role

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

See who has a role: right-click a role on a profile, a server's icon or a message that mentions roles, or type /inrole. Pick any of the server's roles from a list, search the people, and copy their names, mentions or IDs or mention them in your message. It lists who the open member list holds, which in a large server is the part Discord has sent. A port of Equicord's InRole and ClickableRoles and BetterDiscord's RoleMembers.

**Port of** [InRole](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/inRole) (Equicord, by nin0dev, GPL-3.0-or-later); [ClickableRoles](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/clickableRoles) (Equicord, by prism, GPL-3.0-or-later); [RoleMembers](https://github.com/zerebos/BetterDiscordAddons/tree/master/Plugins/RoleMembers) (BetterDiscord, by Zerebos, see the original). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Show Member Counts | Switch, off by default. Shows how many members have each role in the role list. Counted from the open member list. |
| List members | As the member list orders them / By name (default: As the member list orders them) |
| Include bots | Switch, on by default |
| Include people who are offline | Switch, on by default |

## Commands

- `/inrole role?`: Know who is in a role

## Permissions

- `servers.read`: reads server details
- `people.read`: reads people's profiles
- `messages.read`: reads your messages
- `clipboard.write`: copy text to your clipboard when you click something in it

## What differs from the original

- Who has a role comes from the open conversation's member list: Discord sends a large server's list a part at a time, so (as the originals warned) people it hasn't sent, often those offline, are missing. ClickableRoles' full count from Discord's role-members endpoint isn't possible: a plugin can't reach Discord's REST API.
- /inrole takes the role's name, @mention or ID as text, or nothing to pick it from a list in the dialog: a Yapfast command option's choices are fixed in the manifest, so it can't list a server's roles itself.
- Clicking a role pill or a role mention in a message doesn't open it (Yapfast has no click hook there); the role's right-click menu, the server's menu (RoleMembers' submenu), the message's menu (InRole's) and /inrole do.
- The dialog follows InRole's modal ("Members of role @Role (N)", one member a line), but each member is a round-avatar row with their name, not a mention pill, and the role is its colour's words "@Role" with no pill behind them: a plugin's text can't draw Discord's mention pills.
- A name in the dialog opens that person's profile.
- Added: search the members, choose any role of the server from a list (with counts when Show Member Counts is on: RoleMembers puts them in the server's role menu, whose rows a plugin can't word as it goes, so here they are in the dialog's role list), leave out bots or offline people, sort by name, and copy their names, mentions or IDs or mention them all in your message.
